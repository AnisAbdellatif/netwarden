// Transparent proxy for speed limits. Every app's flow is relayed through our own connection
// from the moment it opens, so a limit set later also slows connections already open. Flows
// are paced by their app's token buckets, unlimited unless the app has a limit.
import Network
import NetworkExtension
import os.log

let log = Logger(subsystem: "me.anisabdellatif.netwarden.proxy", category: "proxy")

final class Provider: NETransparentProxyProvider {
    private var lastMessage = Date()
    private var watchdog: DispatchSourceTimer?

    /// The app sends its rules every 5 s (`netcore::backend::HEARTBEAT`) and an empty set on
    /// quit. When the messages stop for 30 s (`LEASE`: crash, force quit or hang) the rules are
    /// dropped too; the next message brings them back.
    private func startWatchdog() {
        lastMessage = Date()
        let t = DispatchSource.makeTimerSource(queue: .main)
        t.schedule(deadline: .now() + 5, repeating: 5)
        t.setEventHandler { [weak self] in
            guard let self, Date().timeIntervalSince(self.lastMessage) > 30 else { return }
            Rules.shared.update("")
        }
        t.resume()
        watchdog = t
    }

    override func handleAppMessage(_ messageData: Data, completionHandler: ((Data?) -> Void)? = nil) {
        Rules.shared.update(String(decoding: messageData, as: UTF8.self))
        DispatchQueue.main.async { self.lastMessage = Date() }
        completionHandler?(Data(Health.shared.report().utf8))
    }

    override func startProxy(options: [String: Any]? = nil, completionHandler: @escaping (Error?) -> Void) {
        log.info("starting proxy in pid \(getpid())")
        let settings = NETransparentProxyNetworkSettings(tunnelRemoteAddress: "127.0.0.1")
        // Intercepts nothing real (192.0.2.0/24 is TEST-NET-1, never routed): the proxy exists
        // only for `handleAppMessage`, because a filter provider gets no app messages. Traffic
        // is limited and blocked in `Filter`, in the kernel fast path.
        settings.includedNetworkRules = [
            NENetworkRule(remoteNetwork: NWHostEndpoint(hostname: "192.0.2.0", port: "0"), remotePrefix: 24, localNetwork: nil, localPrefix: 0, protocol: .any, direction: .outbound),
        ]
        setTunnelNetworkSettings(settings) { error in
            log.info("proxy started, error: \(String(describing: error), privacy: .public)")
            if error == nil { DispatchQueue.main.async { self.startWatchdog() } }
            completionHandler(error)
        }
    }

    override func stopProxy(with reason: NEProviderStopReason, completionHandler: @escaping () -> Void) {
        log.info("proxy stopped: \(reason.rawValue)")
        watchdog?.cancel()
        Rules.shared.update("")
        completionHandler()
    }

    override func handleNewFlow(_ flow: NEAppProxyFlow) -> Bool { false }

    /// Never limited: other network extensions, system or app extensions (VPN tunnels, other
    /// proxies), and the system DNS resolver.
    static func passThrough(_ key: String) -> Bool {
        key.hasPrefix("/library/systemextensions/") || key.contains(".appex/") || key == "/usr/sbin/mdnsresponder"
    }
}

/// Relay counts over the last one to two minutes, for the app's doctor (`netplatform::macos`
/// `health_checks`): a connection loop shows as one app opening hundreds of connections to
/// one destination, a stall as many failures, a leak as running out of sockets.
final class Health {
    static let shared = Health()
    private struct Window {
        var relays = 0, failed = 0, slow = 0, noSockets = 0
        var byDest: [String: Int] = [:]
    }
    private let lock = NSLock()
    private var since = Date()
    private var prev = Window(), cur = Window()

    /// Called with `lock` held: starts a new window each minute.
    private func rotate() {
        let age = Date().timeIntervalSince(since)
        guard age >= 60 else { return }
        prev = age < 120 ? cur : Window()
        cur = Window()
        since = Date()
    }
    private func add(_ f: (inout Window) -> Void) { lock.lock(); rotate(); f(&cur); lock.unlock() }

    func relayed(_ dest: String) { add { $0.relays += 1; $0.byDest[dest, default: 0] += 1 } }
    func slow() { add { $0.slow += 1 } }
    func failed(_ error: Error) {
        let out: Set<POSIXErrorCode> = [.ENOMEM, .ENOBUFS, .EMFILE, .ENFILE]
        let noSockets: Bool
        if case .posix(let c)? = error as? NWError { noSockets = out.contains(c) } else { noSockets = false }
        add { $0.failed += 1; if noSockets { $0.noSockets += 1 } }
    }

    /// `key value` lines; `top <count> <app -> destination>` is the busiest destination.
    func report() -> String {
        lock.lock(); defer { lock.unlock() }
        rotate()
        let secs = Int(Date().timeIntervalSince(since)) + (prev.relays > 0 ? 60 : 0)
        let top = prev.byDest.merging(cur.byDest, uniquingKeysWith: +).max { $0.value < $1.value }
        var t = "window \(secs)\nrelays \(prev.relays + cur.relays)\nfailed \(prev.failed + cur.failed)\n"
        t += "slow \(prev.slow + cur.slow)\nnosockets \(prev.noSockets + cur.noSockets)\n"
        if let top { t += "top \(top.value) \(top.key)\n" }
        return t
    }
}
