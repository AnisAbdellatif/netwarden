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
        completionHandler?(Data(Health.shared.report().utf8))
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

    private let relayCountLock = NSLock()
    private var relayed = 0

    override func handleNewFlow(_ flow: NEAppProxyFlow) -> Bool {
        guard let key = Rules.key(flow.metaData.sourceAppAuditToken), !Self.passThrough(key) else { return false }
        let buckets = Rules.shared.buckets(for: key)
        relayCountLock.lock()
        relayed += 1
        let count = relayed
        relayCountLock.unlock()
        if count % 200 == 1 { log.info("relayed \(count) flows, latest from \(key, privacy: .public)") }
        if let tcp = flow as? NEAppProxyTCPFlow, let ep = tcp.remoteEndpoint as? NWHostEndpoint {
            if ep.hostname == "localhost" { return false } // loopback addresses are excluded in startProxy
            TCPRelay(flow: tcp, to: ep, buckets: buckets, key: key).start()
            return true
        }
        if let udp = flow as? NEAppProxyUDPFlow {
            Health.shared.relayed("\(key) (UDP)")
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

/// Relays one TCP flow through a plain BSD socket. Network.framework would apply the system
/// proxy (PAC) to an NWConnection despite `preferNoProxies`: with AdGuard's automatic proxy
/// that sent every relay into AdGuard, whose own connections were relayed again, in a loop.
/// Pacing a direction holds back the next read, so TCP flow control slows the sender down.
/// Everything runs on `queue`.
private final class TCPRelay {
    private let flow: NEAppProxyTCPFlow
    private let host: String, port: String
    private let buckets: (down: TokenBucket, up: TokenBucket)
    private let queue = DispatchQueue(label: "tcp-relay")
    private let scope: Int // interface index the socket is bound to, 0 = none
    private var fd: Int32 = -1
    private var reader: DispatchSourceRead?, writer: DispatchSourceWrite?
    private var readerOn = false, writerOn = false // sources start inactive
    private var pending = Data() // upload bytes the socket hasn't taken yet
    private var buf = [UInt8](repeating: 0, count: 64 * 1024)
    private var connectTimeout: DispatchWorkItem?
    private var connected = false
    private var closed = false
    private var endedDirections = 0 // directions that ended cleanly; the relay closes when both have
    private let label: String // app and destination, for the failure log
    private let started = Date()

    init(flow: NEAppProxyTCPFlow, to ep: NWHostEndpoint, buckets: (down: TokenBucket, up: TokenBucket), key: String) {
        self.flow = flow
        host = ep.hostname
        port = ep.port
        label = "\(key) -> \(ep.hostname):\(ep.port)"
        self.buckets = buckets
        scope = Interfaces.scoped(flow)?.index ?? 0
        Health.shared.relayed(label)
    }

    func start() { queue.async { self.connect() } }

    private func connect() {
        var hints = addrinfo()
        hints.ai_flags = AI_NUMERICSERV
        hints.ai_socktype = SOCK_STREAM
        var res: UnsafeMutablePointer<addrinfo>?
        // shortcut: only the first address is tried; flows nearly always carry one IP already.
        guard getaddrinfo(host, port, &hints, &res) == 0, let ai = res?.pointee else { return fail(EHOSTUNREACH) }
        defer { freeaddrinfo(res) }
        fd = socket(ai.ai_family, SOCK_STREAM, IPPROTO_TCP)
        guard fd >= 0 else { return fail(errno) }
        let fd = fd
        var live = 2 // the fd is closed once both sources are cancelled
        let done = { live -= 1; if live == 0 { Darwin.close(fd) } }
        let r = DispatchSource.makeReadSource(fileDescriptor: fd, queue: queue)
        r.setEventHandler { self.download() }
        r.setCancelHandler(handler: done)
        let w = DispatchSource.makeWriteSource(fileDescriptor: fd, queue: queue)
        w.setEventHandler { self.writable() }
        w.setCancelHandler(handler: done)
        reader = r
        writer = w

        var on: Int32 = 1, idle: Int32 = 60, index = UInt32(scope)
        let size = socklen_t(MemoryLayout<Int32>.size)
        setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &on, size)
        setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &on, size) // the app's Nagle setting isn't visible
        // The app's keepalives stop at the relay: keep NAT mappings alive and notice dead peers.
        setsockopt(fd, SOL_SOCKET, SO_KEEPALIVE, &on, size)
        setsockopt(fd, IPPROTO_TCP, TCP_KEEPALIVE, &idle, size)
        if scope != 0 {
            _ = ai.ai_family == AF_INET ? setsockopt(fd, IPPROTO_IP, IP_BOUND_IF, &index, size)
                                        : setsockopt(fd, IPPROTO_IPV6, IPV6_BOUND_IF, &index, size)
        }
        _ = fcntl(fd, F_SETFL, O_NONBLOCK)
        guard Darwin.connect(fd, ai.ai_addr, ai.ai_addrlen) == 0 || errno == EINPROGRESS else { return fail(errno) }
        setWriter(true) // writable = connected or failed
        let timeout = DispatchWorkItem { [weak self] in
            guard let self, !self.connected else { return }
            self.fail(ETIMEDOUT)
        }
        connectTimeout = timeout
        queue.asyncAfter(deadline: .now() + 30, execute: timeout)
    }

    private func writable() {
        guard !closed else { return }
        if connected { return flush() }
        var err: Int32 = 0
        var len = socklen_t(MemoryLayout<Int32>.size)
        getsockopt(fd, SOL_SOCKET, SO_ERROR, &err, &len)
        guard err == 0 else { return fail(err) }
        connected = true
        connectTimeout?.cancel()
        connectTimeout = nil
        setWriter(false)
        let t = Date().timeIntervalSince(started)
        if t > 1 { Health.shared.slow() }
        if t > 1 { log.info("slow connect \(t, format: .fixed(precision: 1)) s: \(self.label, privacy: .public)") }
        flow.open(withLocalEndpoint: nil) { error in
            self.queue.async {
                if error != nil { return self.close(error) }
                self.setReader(true)
                self.upload()
            }
        }
    }

    private func upload() {
        flow.readData { data, error in
            self.queue.async {
                guard !self.closed else { return }
                guard error == nil else { return self.close(error) }
                guard let data, !data.isEmpty else {
                    // The app closed its sending side: pass the end on, keep downloading.
                    shutdown(self.fd, SHUT_WR)
                    return self.directionEnded()
                }
                self.buckets.up.pace(data.count, on: self.queue) {
                    guard !self.closed else { return }
                    self.pending = data
                    self.flush()
                }
            }
        }
    }

    /// Writes what's pending; once all of it is out, reads the app's next chunk.
    private func flush() {
        while !pending.isEmpty {
            let n = pending.withUnsafeBytes { Darwin.write(fd, $0.baseAddress, $0.count) }
            if n < 0 {
                let e = errno
                if e == EAGAIN || e == EINTR { return setWriter(true) }
                return fail(e)
            }
            pending.removeFirst(n)
        }
        setWriter(false)
        upload()
    }

    private func download() {
        guard !closed else { return }
        let n = read(fd, &buf, buf.count)
        if n < 0 {
            let e = errno
            return e == EAGAIN || e == EINTR ? () : fail(e)
        }
        setReader(false)
        // The server closed its side: pass the end on to the app, which may still be uploading.
        if n == 0 {
            flow.closeWriteWithError(nil)
            return directionEnded()
        }
        let data = Data(buf[..<n])
        buckets.down.pace(n, on: queue) {
            guard !self.closed else { return }
            self.flow.write(data) { e in
                self.queue.async {
                    if e != nil { return self.close(e) }
                    if !self.closed { self.setReader(true) }
                }
            }
        }
    }

    private func setReader(_ on: Bool) {
        guard let reader, on != readerOn else { return }
        on ? reader.resume() : reader.suspend()
        readerOn = on
    }
    private func setWriter(_ on: Bool) {
        guard let writer, on != writerOn else { return }
        on ? writer.resume() : writer.suspend()
        writerOn = on
    }

    private func directionEnded() {
        endedDirections += 1
        if endedDirections == 2 { close() }
    }

    private func fail(_ code: Int32) { close(NWError.posix(POSIXErrorCode(rawValue: code) ?? .EIO)) }

    private func close(_ error: Error? = nil) {
        guard !closed else { return }
        closed = true
        connectTimeout?.cancel()
        connectTimeout = nil
        if let error {
            Health.shared.failed(error)
            let what = connected ? "relay ended with error" : "connect failed"
            log.info("\(what, privacy: .public) after \(Date().timeIntervalSince(self.started), format: .fixed(precision: 1)) s: \(self.label, privacy: .public): \(String(describing: error), privacy: .public)")
        }
        // A suspended or never-started source must be resumed before it can be cancelled.
        setReader(true)
        setWriter(true)
        reader?.cancel()
        writer?.cancel()
        reader = nil
        writer = nil
        pending = Data()
        let e = flowError(error)
        flow.closeReadWithError(e)
        flow.closeWriteWithError(e)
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
    private var buf = [UInt8](repeating: 0, count: 64 * 1024)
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
        if let portNum = UInt16(ep.port) {
            var addr4 = sockaddr_in()
            if inet_pton(AF_INET, ep.hostname, &addr4.sin_addr) == 1 {
                addr4.sin_len = UInt8(MemoryLayout<sockaddr_in>.size)
                addr4.sin_family = sa_family_t(AF_INET)
                addr4.sin_port = portNum.bigEndian
                guard let fd = socket(AF_INET) else { return }
                _ = withUnsafePointer(to: &addr4) { sa in
                    sa.withMemoryRebound(to: sockaddr.self, capacity: 1) { p in
                        data.withUnsafeBytes { sendto(fd, $0.baseAddress, data.count, 0, p, socklen_t(MemoryLayout<sockaddr_in>.size)) }
                    }
                }
                return
            }
            var addr6 = sockaddr_in6()
            if inet_pton(AF_INET6, ep.hostname, &addr6.sin6_addr) == 1 {
                addr6.sin6_len = UInt8(MemoryLayout<sockaddr_in6>.size)
                addr6.sin6_family = sa_family_t(AF_INET6)
                addr6.sin6_port = portNum.bigEndian
                guard let fd = socket(AF_INET6) else { return }
                _ = withUnsafePointer(to: &addr6) { sa in
                    sa.withMemoryRebound(to: sockaddr.self, capacity: 1) { p in
                        data.withUnsafeBytes { sendto(fd, $0.baseAddress, data.count, 0, p, socklen_t(MemoryLayout<sockaddr_in6>.size)) }
                    }
                }
                return
            }
        }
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
