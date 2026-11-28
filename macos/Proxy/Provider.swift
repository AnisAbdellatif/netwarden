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

    /// The app sends its rules every 5 s and an empty set on quit. When the messages stop
    /// (crash or force quit) the rules are dropped too. Relaying goes on either way, so flows
    /// opened while NetWarden is closed can still be limited once it runs again.
    private func startWatchdog() {
        lastMessage = Date()
        let t = DispatchSource.makeTimerSource(queue: .main)
        t.schedule(deadline: .now() + 10, repeating: 10)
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
        completionHandler?(nil)
    }

    override func startProxy(options: [String: Any]? = nil, completionHandler: @escaping (Error?) -> Void) {
        log.info("starting proxy in pid \(getpid())")
        let settings = NETransparentProxyNetworkSettings(tunnelRemoteAddress: "127.0.0.1")
        settings.includedNetworkRules = [
            NENetworkRule(remoteNetwork: nil, remotePrefix: 0, localNetwork: nil, localPrefix: 0, protocol: .TCP, direction: .outbound),
            NENetworkRule(remoteNetwork: nil, remotePrefix: 0, localNetwork: nil, localPrefix: 0, protocol: .UDP, direction: .outbound),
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

    private var relayed = 0

    override func handleNewFlow(_ flow: NEAppProxyFlow) -> Bool {
        guard let key = Rules.key(flow.metaData.sourceAppAuditToken), !Self.passThrough(key) else { return false }
        let buckets = Rules.shared.buckets(for: key)
        relayed += 1
        if relayed % 200 == 1 { log.info("relayed \(self.relayed) flows, latest from \(key, privacy: .public)") }
        if let tcp = flow as? NEAppProxyTCPFlow, let ep = tcp.remoteEndpoint as? NWHostEndpoint {
            // Like the Windows limiter, loopback traffic isn't limited.
            if ep.hostname.hasPrefix("127.") || ep.hostname == "::1" || ep.hostname == "localhost" { return false }
            TCPRelay(flow: tcp, to: ep, buckets: buckets).start()
            return true
        }
        if let udp = flow as? NEAppProxyUDPFlow {
            UDPRelay(flow: udp, buckets: buckets).start()
            return true
        }
        return false
    }

    /// Never relayed: other network extensions (VPN tunnels, other proxies: relaying them can
    /// chain or loop proxies) and the system DNS resolver.
    static func passThrough(_ key: String) -> Bool {
        key.hasPrefix("/library/systemextensions/") || key == "/usr/sbin/mdnsresponder"
    }
}

/// Relays one TCP flow through our own connection. Pacing a direction holds back the next
/// read, so TCP flow control slows the sender down.
private final class TCPRelay {
    private let flow: NEAppProxyTCPFlow
    private let conn: NWConnection
    private let buckets: (down: TokenBucket, up: TokenBucket)
    private let queue = DispatchQueue(label: "tcp-relay")
    private var closed = false

    init(flow: NEAppProxyTCPFlow, to ep: NWHostEndpoint, buckets: (down: TokenBucket, up: TokenBucket)) {
        self.flow = flow
        self.buckets = buckets
        conn = NWConnection(host: NWEndpoint.Host(ep.hostname), port: NWEndpoint.Port(ep.port) ?? .any, using: .tcp)
    }

    func start() {
        conn.stateUpdateHandler = { state in
            switch state {
            case .ready:
                self.flow.open(withLocalEndpoint: nil) { error in
                    if error != nil { return self.close() }
                    self.upload()
                    self.download()
                }
            case .failed, .cancelled: self.close()
            default: break
            }
        }
        conn.start(queue: queue)
    }

    private func upload() {
        flow.readData { data, error in
            guard error == nil else { return self.close() }
            guard let data, !data.isEmpty else {
                // The app closed its sending side: pass the end on, keep downloading.
                return self.conn.send(content: nil, contentContext: .finalMessage, isComplete: true, completion: .idempotent)
            }
            self.queue.after(self.buckets.up.take(data.count)) {
                self.conn.send(content: data, completion: .contentProcessed { e in e == nil ? self.upload() : self.close() })
            }
        }
    }

    private func download() {
        conn.receive(minimumIncompleteLength: 1, maximumLength: 64 * 1024) { data, _, done, error in
            guard let data, !data.isEmpty else { return done || error != nil ? self.close() : self.download() }
            self.queue.after(self.buckets.down.take(data.count)) {
                self.flow.write(data) { e in
                    if e != nil || done { self.close() } else { self.download() }
                }
            }
        }
    }

    private func close() {
        queue.async {
            guard !self.closed else { return }
            self.closed = true
            self.conn.stateUpdateHandler = nil // breaks the conn → handler → self cycle
            self.conn.cancel()
            self.flow.closeReadWithError(nil)
            self.flow.closeWriteWithError(nil)
        }
    }
}

/// Relays one UDP flow with a connection per remote endpoint. Pacing holds back reads, so
/// the kernel drops what overflows and QUIC backs off as it would on a slow link.
private final class UDPRelay {
    private let flow: NEAppProxyUDPFlow
    private let buckets: (down: TokenBucket, up: TokenBucket)
    private let queue = DispatchQueue(label: "udp-relay")
    private var conns: [String: NWConnection] = [:]
    private var closed = false

    init(flow: NEAppProxyUDPFlow, buckets: (down: TokenBucket, up: TokenBucket)) {
        self.flow = flow
        self.buckets = buckets
    }

    func start() {
        flow.open(withLocalEndpoint: nil) { error in error == nil ? self.upload() : self.close() }
    }

    private func upload() {
        flow.readDatagrams { datagrams, endpoints, error in
            guard let datagrams, let endpoints, error == nil, !datagrams.isEmpty else { return self.close() }
            let size = datagrams.reduce(0) { $0 + $1.count }
            self.queue.after(self.buckets.up.take(size)) {
                guard !self.closed else { return }
                for (data, ep) in zip(datagrams, endpoints) {
                    guard let ep = ep as? NWHostEndpoint else { continue }
                    self.connection(to: ep)?.send(content: data, completion: .idempotent)
                }
                self.upload()
            }
        }
    }

    /// Called on `queue`.
    private func connection(to ep: NWHostEndpoint) -> NWConnection? {
        let key = "\(ep.hostname) \(ep.port)"
        if let c = conns[key] { return c }
        guard let port = NWEndpoint.Port(ep.port) else { return nil }
        let c = NWConnection(host: NWEndpoint.Host(ep.hostname), port: port, using: .udp)
        conns[key] = c
        c.start(queue: queue)
        download(from: c, replyAs: ep)
        return c
    }

    private func download(from c: NWConnection, replyAs ep: NWHostEndpoint) {
        c.receiveMessage { data, _, _, error in
            guard error == nil, !self.closed else { return }
            guard let data, !data.isEmpty else { return self.download(from: c, replyAs: ep) }
            self.queue.after(self.buckets.down.take(data.count)) {
                self.flow.writeDatagrams([data], sentBy: [ep]) { e in if e != nil { self.close() } }
                self.download(from: c, replyAs: ep)
            }
        }
    }

    private func close() {
        queue.async {
            guard !self.closed else { return }
            self.closed = true
            self.conns.values.forEach { $0.cancel() }
            self.conns = [:]
            self.flow.closeReadWithError(nil)
            self.flow.closeWriteWithError(nil)
        }
    }
}

extension DispatchQueue {
    /// Runs `work` after `delay` seconds, without a timer when there is nothing to wait for.
    func after(_ delay: TimeInterval, execute work: @escaping () -> Void) {
        if delay > 0 { asyncAfter(deadline: .now() + delay, execute: work) } else { async(execute: work) }
    }
}
