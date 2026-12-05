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
    /// dropped too; the next message brings them back. Relaying goes on either way, so flows
    /// opened while NetWarden is closed can still be limited once it runs again.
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
        completionHandler?(nil)
    }

    override func startProxy(options: [String: Any]? = nil, completionHandler: @escaping (Error?) -> Void) {
        log.info("starting proxy in pid \(getpid())")
        let settings = NETransparentProxyNetworkSettings(tunnelRemoteAddress: "127.0.0.1")
        settings.includedNetworkRules = [
            NENetworkRule(remoteNetwork: nil, remotePrefix: 0, localNetwork: nil, localPrefix: 0, protocol: .TCP, direction: .outbound),
            NENetworkRule(remoteNetwork: nil, remotePrefix: 0, localNetwork: nil, localPrefix: 0, protocol: .UDP, direction: .outbound),
        ]
        // Never relayed: loopback (like the Windows limiter), link-local, multicast and
        // broadcast (LAN discovery), which keep the app's own socket.
        settings.excludedNetworkRules = [
            ("127.0.0.0", 8), ("::1", 128), ("169.254.0.0", 16), ("fe80::", 10),
            ("224.0.0.0", 4), ("ff00::", 8), ("255.255.255.255", 32),
        ].map { NENetworkRule(destinationNetwork: NWHostEndpoint(hostname: $0.0, port: "0"), prefix: $0.1, protocol: .any) }
        _ = Interfaces.monitor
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
            if ep.hostname == "localhost" { return false } // loopback addresses are excluded in startProxy
            TCPRelay(flow: tcp, to: ep, buckets: buckets, key: key).start()
            return true
        }
        if let udp = flow as? NEAppProxyUDPFlow {
            UDPRelay(flow: udp, buckets: buckets).start()
            return true
        }
        return false
    }

    /// Never relayed: other network extensions, system or app extensions (VPN tunnels, other
    /// proxies: relaying them can chain or loop proxies), and the system DNS resolver.
    static func passThrough(_ key: String) -> Bool {
        key.hasPrefix("/library/systemextensions/") || key.contains(".appex/") || key == "/usr/sbin/mdnsresponder"
    }
}

/// The interfaces the system can route through, best first, kept current.
enum Interfaces {
    private static let lock = NSLock()
    private static var all: [NWInterface] = []
    static let monitor: NWPathMonitor = {
        let m = NWPathMonitor()
        m.pathUpdateHandler = { path in lock.lock(); all = path.availableInterfaces; lock.unlock() }
        m.start(queue: DispatchQueue(label: "interfaces"))
        return m
    }()

    /// The interface the app scoped its socket to, when the system wouldn't pick it anyway: a
    /// VPN client's own traffic, sent over Wi-Fi while its tunnel is the default route, must
    /// not be relayed into that tunnel. Nil (route normally) for everything else.
    static func scoped(_ flow: NEAppProxyFlow) -> NWInterface? {
        guard let i = flow.networkInterface else { return nil }
        let name = String(cString: nw_interface_get_name(i))
        lock.lock(); defer { lock.unlock() }
        guard all.first?.name != name else { return nil }
        return all.first { $0.name == name }
    }
}

/// What the app sees when its relayed connection fails: refused, timed out, unreachable or
/// reset, as if its own socket had failed. Nil for a clean end.
private func flowError(_ error: Error?) -> Error? {
    guard let error else { return nil }
    let code: NEAppProxyFlowError.Code
    switch error as? NWError {
    case .posix(.ECONNREFUSED)?: code = .refused
    case .posix(.ETIMEDOUT)?: code = .timedOut
    case .posix(.EHOSTUNREACH)?, .posix(.ENETUNREACH)?, .posix(.EHOSTDOWN)?, .posix(.ENETDOWN)?: code = .hostUnreachable
    case .posix(.ECONNRESET)?, .posix(.EPIPE)?: code = .peerReset
    default: code = .aborted
    }
    return NEAppProxyFlowError(code)
}

/// Relays one TCP flow through our own connection. Pacing a direction holds back the next
/// read, so TCP flow control slows the sender down.
private final class TCPRelay {
    private let flow: NEAppProxyTCPFlow
    private let conn: NWConnection
    private let buckets: (down: TokenBucket, up: TokenBucket)
    private let queue = DispatchQueue(label: "tcp-relay")
    private var closed = false
    private var endedDirections = 0 // directions that ended cleanly; the relay closes when both have
    private let label: String // app and destination, for the failure log
    private let started = Date()

    init(flow: NEAppProxyTCPFlow, to ep: NWHostEndpoint, buckets: (down: TokenBucket, up: TokenBucket), key: String) {
        self.flow = flow
        label = "\(key) -> \(ep.hostname):\(ep.port)"
        self.buckets = buckets
        let tcp = NWProtocolTCP.Options()
        tcp.noDelay = true // the app's own Nagle setting isn't visible; don't add a delay on top
        // The app's keepalives stop at the relay: keep NAT mappings alive and notice dead peers.
        tcp.enableKeepalive = true
        tcp.keepaliveIdle = 60
        let params = NWParameters(tls: nil, tcp: tcp)
        params.preferNoProxies = true // the app's raw socket wouldn't use the system proxy
        params.requiredInterface = Interfaces.scoped(flow)
        conn = NWConnection(host: NWEndpoint.Host(ep.hostname), port: NWEndpoint.Port(ep.port) ?? .any, using: params)
    }

    func start() {
        conn.stateUpdateHandler = { state in
            switch state {
            case .ready:
                let t = Date().timeIntervalSince(self.started)
                if t > 1 { log.info("slow connect \(t, format: .fixed(precision: 1)) s: \(self.label, privacy: .public)") }
                self.flow.open(withLocalEndpoint: nil) { error in
                    if error != nil { return self.close(error) }
                    self.upload()
                    self.download()
                }
            // Refused, unreachable or timed out: NWConnection waits for a network change to
            // retry, but the app should fail now, like its own socket would.
            case .waiting(let e), .failed(let e):
                log.info("connect failed after \(Date().timeIntervalSince(self.started), format: .fixed(precision: 1)) s: \(self.label, privacy: .public): \(e.debugDescription, privacy: .public)")
                self.close(e)
            case .cancelled: self.close()
            default: break
            }
        }
        conn.start(queue: queue)
    }

    private func upload() {
        flow.readData { data, error in
            guard error == nil else { return self.close(error) }
            guard let data, !data.isEmpty else {
                // The app closed its sending side: pass the end on, keep downloading.
                return self.conn.send(content: nil, contentContext: .finalMessage, isComplete: true, completion: .contentProcessed { e in
                    e == nil ? self.directionEnded() : self.close(e)
                })
            }
            self.buckets.up.pace(data.count, on: self.queue) {
                self.conn.send(content: data, completion: .contentProcessed { e in e == nil ? self.upload() : self.close(e) })
            }
        }
    }

    private func download() {
        conn.receive(minimumIncompleteLength: 1, maximumLength: 64 * 1024) { data, _, done, error in
            guard let data, !data.isEmpty else {
                return error != nil ? self.close(error) : done ? self.downloadEnded() : self.download()
            }
            self.buckets.down.pace(data.count, on: self.queue) {
                self.flow.write(data) { e in
                    if e != nil { self.close(e) } else if done { self.downloadEnded() } else { self.download() }
                }
            }
        }
    }

    /// The server closed its side: pass the end on to the app, which may still be uploading.
    private func downloadEnded() {
        flow.closeWriteWithError(nil)
        directionEnded()
    }
    private func directionEnded() {
        queue.async {
            self.endedDirections += 1
            if self.endedDirections == 2 { self.close() }
        }
    }
    private func close(_ error: Error? = nil) {
        queue.async {
            guard !self.closed else { return }
            self.closed = true
            if let error { log.info("relay ended with error after \(Date().timeIntervalSince(self.started), format: .fixed(precision: 1)) s: \(self.label, privacy: .public): \(String(describing: error), privacy: .public)") }
            self.conn.stateUpdateHandler = nil // breaks the conn → handler → self cycle
            self.conn.cancel()
            let e = flowError(error)
            self.flow.closeReadWithError(e)
            self.flow.closeWriteWithError(e)
        }
    }
}

/// Relays one UDP flow through one unconnected socket per address family, like the app's own
/// socket: one local port for every peer (STUN and NAT traversal see the port the peers see),
/// replies from any address, and a route picked per datagram, so it survives network changes.
/// Pacing holds back reads, so the kernel drops what overflows and QUIC backs off as it would
/// on a slow link.
private final class UDPRelay {
    private let flow: NEAppProxyUDPFlow
    private let buckets: (down: TokenBucket, up: TokenBucket)
    private let queue = DispatchQueue(label: "udp-relay")
    private let scope: Int // interface index the sockets are bound to, 0 = none
    private var sockets: [Int32: (fd: Int32, source: DispatchSourceRead)] = [:] // by address family
    private var paused: Set<Int32> = [] // fds whose source is suspended for pacing
    private var closed = false

    init(flow: NEAppProxyUDPFlow, buckets: (down: TokenBucket, up: TokenBucket)) {
        self.flow = flow
        self.buckets = buckets
        scope = Interfaces.scoped(flow)?.index ?? 0
    }

    func start() {
        flow.open(withLocalEndpoint: nil) { error in error == nil ? self.upload() : self.close(error) }
    }

    private func upload() {
        flow.readDatagrams { datagrams, endpoints, error in
            guard let datagrams, let endpoints, error == nil, !datagrams.isEmpty else { return self.close(error) }
            let size = datagrams.reduce(0) { $0 + $1.count }
            self.buckets.up.pace(size, on: self.queue) {
                guard !self.closed else { return }
                for (data, ep) in zip(datagrams, endpoints) {
                    if let ep = ep as? NWHostEndpoint { self.send(data, to: ep) }
                }
                self.upload()
            }
        }
    }

    /// Called on `queue`. A datagram that can't go out is dropped, as the network would.
    private func send(_ data: Data, to ep: NWHostEndpoint) {
        var hints = addrinfo()
        hints.ai_flags = AI_NUMERICSERV
        hints.ai_socktype = SOCK_DGRAM
        var res: UnsafeMutablePointer<addrinfo>?
        guard getaddrinfo(ep.hostname, ep.port, &hints, &res) == 0, let ai = res?.pointee else { return }
        defer { freeaddrinfo(res) }
        guard let fd = socket(ai.ai_family) else { return }
        _ = data.withUnsafeBytes { sendto(fd, $0.baseAddress, data.count, 0, ai.ai_addr, ai.ai_addrlen) }
    }

    /// Called on `queue`: the flow's socket for an address family, opened on first use.
    private func socket(_ family: Int32) -> Int32? {
        if let s = sockets[family] { return s.fd }
        let fd = Darwin.socket(family, SOCK_DGRAM, IPPROTO_UDP)
        guard fd >= 0 else { return nil }
        var on: Int32 = 1, index = UInt32(scope)
        let size = socklen_t(MemoryLayout<Int32>.size)
        if family == AF_INET { setsockopt(fd, SOL_SOCKET, SO_BROADCAST, &on, size) }
        if scope != 0 {
            _ = family == AF_INET ? setsockopt(fd, IPPROTO_IP, IP_BOUND_IF, &index, size)
                                  : setsockopt(fd, IPPROTO_IPV6, IPV6_BOUND_IF, &index, size)
        }
        _ = fcntl(fd, F_SETFL, O_NONBLOCK)
        let source = DispatchSource.makeReadSource(fileDescriptor: fd, queue: queue)
        source.setEventHandler { self.download(fd, source) }
        source.setCancelHandler { Darwin.close(fd) }
        sockets[family] = (fd, source)
        source.resume()
        return fd
    }

    /// Called on `queue` when a socket has datagrams: passes them to the app, then pauses the
    /// socket until the download limit allows more.
    private func download(_ fd: Int32, _ source: DispatchSourceRead) {
        guard !closed else { return }
        var datagrams: [Data] = [], senders: [NWHostEndpoint] = []
        var buf = [UInt8](repeating: 0, count: 64 * 1024)
        while datagrams.count < 64 {
            var addr = sockaddr_storage()
            var len = socklen_t(MemoryLayout<sockaddr_storage>.size)
            let n = withUnsafeMutablePointer(to: &addr) {
                $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { recvfrom(fd, &buf, buf.count, 0, $0, &len) }
            }
            guard n >= 0 else { break }
            if let ep = Self.endpoint(&addr) { datagrams.append(Data(buf[..<n])); senders.append(ep) }
        }
        guard !datagrams.isEmpty else { return }
        flow.writeDatagrams(datagrams, sentBy: senders) { e in if e != nil { self.close(e) } }
        source.suspend()
        paused.insert(fd)
        buckets.down.pace(datagrams.reduce(0) { $0 + $1.count }, on: queue) {
            if self.paused.remove(fd) != nil { source.resume() }
        }
    }

    private static func endpoint(_ addr: inout sockaddr_storage) -> NWHostEndpoint? {
        var host = [CChar](repeating: 0, count: Int(NI_MAXHOST)), port = [CChar](repeating: 0, count: Int(NI_MAXSERV))
        let len = socklen_t(addr.ss_len)
        let ok = withUnsafePointer(to: &addr) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                getnameinfo($0, len, &host, socklen_t(host.count), &port, socklen_t(port.count), NI_NUMERICHOST | NI_NUMERICSERV)
            }
        }
        return ok == 0 ? NWHostEndpoint(hostname: String(cString: host), port: String(cString: port)) : nil
    }

    private func close(_ error: Error? = nil) {
        queue.async {
            guard !self.closed else { return }
            self.closed = true
            for s in self.sockets.values {
                // A suspended source must be resumed before it can be cancelled and released.
                if self.paused.remove(s.fd) != nil { s.source.resume() }
                s.source.cancel()
            }
            self.sockets = [:]
            let e = flowError(error)
            self.flow.closeReadWithError(e)
            self.flow.closeWriteWithError(e)
        }
    }
}
