// Content filter for blocking: drops incoming or outgoing flows of apps with a deny rule.
// Every flow stays watched: it looks again after each `chunk` bytes, so a deny rule set later
// also cuts connections already open (at their next data). Each look sees one byte; the rest
// passes untouched.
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
        completionHandler()
    }

    override func handleNewFlow(_ flow: NEFilterFlow) -> NEFilterNewFlowVerdict {
        guard flow is NEFilterSocketFlow else { return .allow() }
        if blocked(flow) { return .drop() }
        if let key = Rules.key(flow.sourceProcessAuditToken), Provider.passThrough(key) { return .allow() }
        return .filterDataVerdict(withFilterInbound: true, peekInboundBytes: 1, filterOutbound: true, peekOutboundBytes: 1)
    }

    override func handleInboundData(from flow: NEFilterFlow, readBytesStartOffset offset: Int, readBytes: Data) -> NEFilterDataVerdict {
        verdict(flow)
    }

    override func handleOutboundData(from flow: NEFilterFlow, readBytesStartOffset offset: Int, readBytes: Data) -> NEFilterDataVerdict {
        verdict(flow)
    }

    override func handleInboundDataComplete(for flow: NEFilterFlow) -> NEFilterDataVerdict { .allow() }
    override func handleOutboundDataComplete(for flow: NEFilterFlow) -> NEFilterDataVerdict { .allow() }

    private let looksLock = NSLock()
    private var looks = 0

    private func verdict(_ flow: NEFilterFlow) -> NEFilterDataVerdict {
        looksLock.lock()
        looks += 1
        let count = looks
        looksLock.unlock()
        if count % 500 == 1 { log.info("filter looked \(count) times") }
        return blocked(flow) ? .drop() : NEFilterDataVerdict(passBytes: chunk, peekBytes: 1)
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
