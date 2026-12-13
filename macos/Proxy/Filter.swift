// Content filter for blocking and speed limits. Every flow stays watched: it looks again after
// each `chunk` bytes, so a rule set later also reaches connections already open (at their next
// data). Each look sees one byte; the rest passes untouched in the kernel. A limited flow gets
// a small slice per look instead, paused (TCP/socket backpressure) until its bucket allows it.
import NetworkExtension

private let chunk = 1 << 20

final class Filter: NEFilterDataProvider {
    override func startFilter(completionHandler: @escaping (Error?) -> Void) {
        log.info("starting filter in pid \(getpid())")
        // No rules + filterData default: every new flow comes to handleNewFlow.
        apply(NEFilterSettings(rules: [], defaultAction: .filterData)) { error in
            log.info("filter started, error: \(String(describing: error), privacy: .public)")
            completionHandler(error)
        }
    }

    override func stopFilter(with reason: NEProviderStopReason, completionHandler: @escaping () -> Void) {
        log.info("filter stopped: \(reason.rawValue)")
        lock.lock(); paused = []; lock.unlock()
        completionHandler()
    }

    override func handleNewFlow(_ flow: NEFilterFlow) -> NEFilterNewFlowVerdict {
        guard flow is NEFilterSocketFlow else { return .allow() }
        if blocked(flow) { return .drop() }
        if let key = Rules.key(flow.sourceProcessAuditToken), Provider.passThrough(key) { return .allow() }
        return .filterDataVerdict(withFilterInbound: true, peekInboundBytes: 1, filterOutbound: true, peekOutboundBytes: 1)
    }

    override func handleInboundData(from flow: NEFilterFlow, readBytesStartOffset offset: Int, readBytes: Data) -> NEFilterDataVerdict {
        verdict(flow, inbound: true)
    }

    override func handleOutboundData(from flow: NEFilterFlow, readBytesStartOffset offset: Int, readBytes: Data) -> NEFilterDataVerdict {
        verdict(flow, inbound: false)
    }

    override func handleInboundDataComplete(for flow: NEFilterFlow) -> NEFilterDataVerdict { done(flow, inbound: true) }
    override func handleOutboundDataComplete(for flow: NEFilterFlow) -> NEFilterDataVerdict { done(flow, inbound: false) }

    private struct Pause: Hashable { let id: UUID; let inbound: Bool }
    private let lock = NSLock()
    private var paused: Set<Pause> = []
    private let paceQueue = DispatchQueue(label: "pace")
    private var looks = 0

    private func done(_ flow: NEFilterFlow, inbound: Bool) -> NEFilterDataVerdict {
        lock.lock(); paused.remove(Pause(id: flow.identifier, inbound: inbound)); lock.unlock()
        return .allow()
    }

    private func verdict(_ flow: NEFilterFlow, inbound: Bool) -> NEFilterDataVerdict {
        looks += 1
        if looks % 500 == 1 { log.info("filter looked \(self.looks) times") }
        if blocked(flow) { return .drop() }
        guard let (key, rate) = limit(flow, inbound: inbound) else { return NEFilterDataVerdict(passBytes: chunk, peekBytes: 1) }
        // About 50 ms of data per look.
        let bytes = min(max(Int(rate / 20), 4096), 65536)
        let slice = NEFilterDataVerdict(passBytes: bytes, peekBytes: 1)
        let buckets = Rules.shared.buckets(for: key)
        let id = Pause(id: flow.identifier, inbound: inbound)
        lock.lock(); paused.insert(id); lock.unlock()
        let wait = (inbound ? buckets.down : buckets.up).pace(bytes, on: paceQueue) { [weak self] in
            guard let self else { return }
            self.lock.lock(); let live = self.paused.remove(id) != nil; self.lock.unlock()
            if live { self.resumeFlow(flow, with: slice) }
        }
        if wait { return .pause() }
        lock.lock(); paused.remove(id); lock.unlock()
        return slice
    }

    /// The app's rate for this direction, if limited.
    private func limit(_ flow: NEFilterFlow, inbound: Bool) -> (key: String, rate: Double)? {
        if Rules.key(flow.sourceProcessAuditToken) == "/usr/sbin/mdnsresponder" { return nil }
        for token in [flow.sourceAppAuditToken, flow.sourceProcessAuditToken] {
            if let (key, rule) = Rules.shared.rule(for: token), case let rate = inbound ? rule.limitIn : rule.limitOut, rate > 0 {
                return (key, rate)
            }
        }
        return nil
    }

    private func blocked(_ flow: NEFilterFlow) -> Bool {
        guard let socket = flow as? NEFilterSocketFlow else { return false }
        let inbound = socket.direction == .inbound
        // The app (for delegated sockets, e.g. a browser's networking helper) and the process.
        for token in [flow.sourceAppAuditToken, flow.sourceProcessAuditToken] {
            if let (key, rule) = Rules.shared.rule(for: token), inbound ? rule.denyIn : rule.denyOut {
                // DNS lookups the system resolver makes for the app: it shares them between apps,
                // so dropping one fails the same lookup for every app. The connections still fail.
                if Rules.key(flow.sourceProcessAuditToken) == "/usr/sbin/mdnsresponder" { return false }
                log.info("blocked \(inbound ? "incoming" : "outgoing", privacy: .public) flow of \(key, privacy: .public)")
                return true
            }
        }
        return false
    }
}
