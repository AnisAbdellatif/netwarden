// App bundle entry point: installs the network extension and turns its content filter (blocking)
// on at the Rust app's request; the filter then stays on, from boot. The proxy (speed limits)
// runs only while the app runs and a limit or priority rule needs it. The app then hands the main
// thread to it (winit runs the NSApplication loop, which also drains the main queue these
// callbacks use).
import AppKit
import NetworkExtension
import SystemExtensions

let extensionID = "me.anisabdellatif.netwarden.proxy"

final class Extension: NSObject, OSSystemExtensionRequestDelegate {
    static let shared = Extension()
    private let lock = NSLock()
    private var code: Int32 = 0
    private var message = "not started"
    private var filterCode: Int32 = 0
    private var filterMessage = "not started"
    private var manager: NETransparentProxyManager?
    private var heartbeat: Timer?
    private var policy = ""
    private var stopping = 0
    /// Set while a deactivation request runs; gets nil on success, else the failure.
    private var removal: ((String?) -> Void)?

    private func set(_ c: Int32, _ m: String) {
        lock.lock(); code = c; message = m; lock.unlock()
    }

    private func setFilter(_ c: Int32, _ m: String) {
        lock.lock(); filterCode = c; filterMessage = m; lock.unlock()
    }

    func snapshot(_ which: Int32) -> (Int32, String) {
        lock.lock(); defer { lock.unlock() }
        if which == 1 {
            guard filterCode == 2 else { return (filterCode, filterMessage) }
            return NEFilterManager.shared().isEnabled
                ? (2, "running") : (3, "the filter was turned off (System Settings → Network → VPN & Filters)")
        }
        guard code == 2, let status = manager?.connection.status else { return (code, message) }
        switch status {
        case .connected: return (2, "running")
        case .connecting, .reasserting: return (1, "starting the proxy")
        default:
            if (status == .disconnected || status == .invalid) && !Extension.needsProxy(policy) {
                return (2, "ready (starts when a speed limit or priority is set)")
            }
            return (3, "the proxy stopped (System Settings → Network → VPN & Filters)")
        }
    }

    func activate() {
        set(1, "installing the network extension")
        setFilter(1, "installing the network extension")
        let request = OSSystemExtensionRequest.activationRequest(forExtensionWithIdentifier: extensionID, queue: .main)
        request.delegate = self
        OSSystemExtensionManager.shared.submitRequest(request)
    }

    func request(_ request: OSSystemExtensionRequest, actionForReplacingExtension existing: OSSystemExtensionProperties,
                 withExtension ext: OSSystemExtensionProperties) -> OSSystemExtensionRequest.ReplacementAction {
        .replace
    }

    func requestNeedsUserApproval(_ request: OSSystemExtensionRequest) {
        let m = "allow NetWarden in System Settings → General → Login Items & Extensions → Network Extensions"
        set(1, m)
        setFilter(1, m)
    }

    func request(_ request: OSSystemExtensionRequest, didFinishWithResult result: OSSystemExtensionRequest.Result) {
        if let done = removal {
            removal = nil
            return done(result == .willCompleteAfterReboot ? "restart your Mac to finish removing the network extension" : nil)
        }
        if result == .willCompleteAfterReboot {
            let m = "restart your Mac to finish updating the network extension"
            set(1, m)
            setFilter(1, m)
            return
        }
        startProxy()
        startFilter()
    }

    func request(_ request: OSSystemExtensionRequest, didFailWithError error: Error) {
        if let done = removal {
            removal = nil
            return done("couldn't remove the network extension: \(error.localizedDescription)")
        }
        let m = "couldn't install the network extension: \(error.localizedDescription)"
        set(3, m)
        setFilter(3, m)
    }

    /// Called on the main queue. The extension reads the rules from the proxy's messages.
    func setPolicy(_ text: String) {
        lock.lock(); policy = text; lock.unlock()
        syncProxy()
    }

    /// The proxy is needed while a rule limits speed (fields 3, 4) or `relay_all` is set.
    private static func needsProxy(_ policy: String) -> Bool {
        policy.split(separator: "\n").contains { line in
            if line == "relay_all" { return true }
            let f = line.split(separator: "\t", omittingEmptySubsequences: false)
            return f.count == 5 && ((Double(f[2]) ?? 0) > 0 || (Double(f[3]) ?? 0) > 0)
        }
    }

    /// Starts or stops the proxy to match the policy, then sends it.
    private func syncProxy() {
        lock.lock(); let text = policy; lock.unlock()
        guard let m = manager else { return }
        let needed = Extension.needsProxy(text)
        switch m.connection.status {
        case .disconnected, .invalid: if needed { try? m.connection.startVPNTunnel() }
        case .connected, .connecting, .reasserting: if !needed { m.connection.stopVPNTunnel() }
        default: break
        }
        send()
    }

    private func send() {
        guard let m = manager, m.connection.status == .connected else { return }
        lock.lock(); let text = policy; lock.unlock()
        try? (m.connection as? NETunnelProviderSession)?.sendProviderMessage(Data(text.utf8))
    }

    /// Starts, stops or restarts the proxy as the policy needs (restarts it after macOS replaced
    /// the extension with a new build). The rules' heartbeat comes from the Rust engine
    /// (`NetBackend::heartbeat`, every 5 s through `set_policy`); when it stops (the engine
    /// crashed, hung or was killed) the extension drops the rules and keeps relaying without
    /// limits. See `Provider.startWatchdog`.
    private func startHeartbeat(_ m: NETransparentProxyManager) {
        heartbeat?.invalidate()
        heartbeat = Timer.scheduledTimer(withTimeInterval: 5, repeats: true) { _ in self.syncProxy() }
    }

    /// On quit: the rules and the proxy stop; the filter keeps running.
    func stop() {
        heartbeat?.invalidate()
        lock.lock(); policy = ""; lock.unlock()
        manager?.connection.stopVPNTunnel()
    }

    /// `NetWarden --disable-extension`: switches the proxy and filter off in the saved settings
    /// (the off switch now that quitting no longer stops them). The app turns them on again
    /// at its next launch.
    func disableAll() {
        stopping += 2
        NETransparentProxyManager.loadAllFromPreferences { managers, _ in
            guard let m = managers?.first else { self.stopping -= 1; return }
            m.isOnDemandEnabled = false
            m.isEnabled = false
            m.connection.stopVPNTunnel()
            m.saveToPreferences { _ in self.stopping -= 1 }
        }
        let f = NEFilterManager.shared()
        f.loadFromPreferences { _ in
            f.isEnabled = false
            f.saveToPreferences { _ in self.stopping -= 1 }
        }
    }

    /// `NetWarden uninstall`: removes the proxy and filter configs, then deactivates the system
    /// extension (macOS asks an administrator to approve). Blocks; call off the main thread.
    func uninstall() -> (Int32, String) {
        guard isAdmin() else { return (1, "uninstalling needs an administrator account") }
        let done = DispatchSemaphore(value: 0)
        var failure: String?
        DispatchQueue.main.async {
            self.heartbeat?.invalidate()  // or it would restart the proxy we remove
            let step = DispatchGroup()
            NETransparentProxyManager.loadAllFromPreferences { managers, _ in
                for m in managers ?? [] {
                    step.enter()
                    m.connection.stopVPNTunnel()
                    m.removeFromPreferences { _ in step.leave() }
                }
                let f = NEFilterManager.shared()
                step.enter()
                f.loadFromPreferences { _ in f.removeFromPreferences { _ in step.leave() } }
                step.notify(queue: .main) {
                    self.removal = { failure = $0; done.signal() }
                    let r = OSSystemExtensionRequest.deactivationRequest(forExtensionWithIdentifier: extensionID, queue: .main)
                    r.delegate = self
                    OSSystemExtensionManager.shared.submitRequest(r)
                }
            }
        }
        // Approval can take a person a while.
        if done.wait(timeout: .now() + 300) == .timedOut { return (1, "timed out waiting for the network extension removal") }
        return failure.map { (1, $0) } ?? (0, "network extension, proxy and filter settings")
    }

    /// CLI mode: reads the system's proxy and filter state without activating anything, so
    /// passive commands (`status`) can show whether the extension runs. Calls `done` on main.
    func probe(_ done: @escaping () -> Void) {
        NETransparentProxyManager.loadAllFromPreferences { managers, _ in
            if let m = managers?.first {
                self.lock.lock(); self.manager = m; self.lock.unlock()
                self.set(2, "running")  // snapshot maps it to the live connection status
            } else {
                self.set(3, "not set up (open NetWarden once)")
            }
            let f = NEFilterManager.shared()
            f.loadFromPreferences { _ in
                f.isEnabled ? self.setFilter(2, "running") : self.setFilter(3, "off")
                done()
            }
        }
    }

    func waitForStop(timeout: TimeInterval = 2) {
        let deadline = Date() + timeout
        while stopping > 0, Date() < deadline {
            RunLoop.main.run(mode: .default, before: Date() + 0.05)
        }
    }

    private func startFilter() {
        setFilter(1, "configuring the filter")
        let f = NEFilterManager.shared()
        f.loadFromPreferences { error in
            if let error { return self.setFilter(3, "couldn't read the filter settings: \(error.localizedDescription)") }
            // Saving makes macOS reload every network extension (it dropped Tailscale), so only when it changed.
            if f.isEnabled, let c = f.providerConfiguration, c.filterSockets, !c.filterPackets,
               c.filterDataProviderBundleIdentifier == extensionID { return self.setFilter(2, "running") }
            let config = NEFilterProviderConfiguration()
            config.filterSockets = true
            config.filterPackets = false
            config.filterDataProviderBundleIdentifier = extensionID
            f.providerConfiguration = config
            f.localizedDescription = "NetWarden"
            f.isEnabled = true
            // The first time, macOS asks the person to allow content filtering.
            f.saveToPreferences { error in
                if let error { return self.setFilter(3, "couldn't turn the filter on: \(error.localizedDescription)") }
                self.setFilter(2, "running")
            }
        }
    }

    private func startProxy(attempt: Int = 0) {
        set(1, "configuring the proxy")
        NETransparentProxyManager.loadAllFromPreferences { managers, error in
            if let error { return self.set(3, "couldn't read the proxy settings: \(error.localizedDescription)") }
            let m = managers?.first ?? NETransparentProxyManager()
            let start = {
                self.lock.lock(); self.manager = m; self.lock.unlock()
                self.set(2, "ready")
                self.startHeartbeat(m)
                self.syncProxy()
            }
            // Older installs also have the on-demand rule, which is saved off once below.
            if m.isEnabled, !m.isOnDemandEnabled, m.protocolConfiguration != nil { return start() }
            // First run: macOS asks the person to allow the proxy configuration.
            let proto = NETunnelProviderProtocol()
            proto.providerBundleIdentifier = extensionID
            proto.serverAddress = "NetWarden"
            m.protocolConfiguration = proto
            m.localizedDescription = "NetWarden"
            m.isEnabled = true
            m.onDemandRules = nil
            m.isOnDemandEnabled = false
            m.saveToPreferences { error in
                if let error {
                    // Fails with "IPC failed" while macOS is still swapping in a new extension build.
                    if attempt < 3 { return DispatchQueue.main.asyncAfter(deadline: .now() + 3) { self.startProxy(attempt: attempt + 1) } }
                    return self.set(3, "couldn't save the proxy settings: \(error.localizedDescription)")
                }
                // A saved configuration must be reloaded before it can start.
                m.loadFromPreferences { _ in start() }
            }
        }
    }
}

/// The icon of the innermost app bundle holding the executable, as straight (not
/// premultiplied) RGBA. Plain executables get none, so the app shows its default icon.
func appIcon(_ path: String, _ size: Int, _ out: UnsafeMutablePointer<UInt8>) -> Bool {
    guard let r = path.range(of: ".app/Contents/MacOS/", options: .backwards) else { return false }
    let icon = NSWorkspace.shared.icon(forFile: String(path[..<r.lowerBound]) + ".app")
    guard let ctx = CGContext(data: out, width: size, height: size, bitsPerComponent: 8, bytesPerRow: size * 4,
                              space: CGColorSpaceCreateDeviceRGB(),
                              bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return false }
    var rect = CGRect(x: 0, y: 0, width: size, height: size)
    guard let image = icon.cgImage(forProposedRect: &rect, context: nil, hints: nil) else { return false }
    ctx.clear(rect)
    ctx.draw(image, in: rect)
    for i in stride(from: 0, to: size * size * 4, by: 4) where out[i + 3] > 0 && out[i + 3] < 255 {
        let a = UInt32(out[i + 3])
        for c in 0..<3 { out[i + c] = UInt8(min(255, UInt32(out[i + c]) * 255 / a)) }
    }
    return true
}

/// The extension calls need the main queue; CLI mode calls the shim from a background thread.
func onMain(_ f: @escaping () -> Void) {
    Thread.isMainThread ? f() : DispatchQueue.main.async(execute: f)
}

/// Whether the calling user is an administrator (a member of the `admin` group, gid 80).
func isAdmin() -> Bool {
    let n = getgroups(0, nil)
    guard n > 0 else { return false }
    var gids = [gid_t](repeating: 0, count: Int(n))
    guard getgroups(n, &gids) >= 0 else { return false }
    return gids.contains(80)
}

let shim = NWShim(
    activate: { onMain { Extension.shared.activate() } },
    state: { which, msg, len in
        let (code, text) = Extension.shared.snapshot(which)
        if let msg, len > 0 {
            _ = text.withCString { strncpy(msg, $0, len - 1) }
            msg[len - 1] = 0
        }
        return code
    },
    stop: { onMain { Extension.shared.stop() } },
    set_policy: { text in
        let s = text.map { String(cString: $0) } ?? ""
        DispatchQueue.main.async { Extension.shared.setPolicy(s) }
    },
    uninstall: { msg, len in
        let (code, text) = Extension.shared.uninstall()
        if let msg, len > 0 {
            _ = text.withCString { strncpy(msg, $0, len - 1) }
            msg[len - 1] = 0
        }
        return code
    },
    icon: { path, size, rgba in
        guard let path, let rgba else { return 0 }
        return appIcon(String(cString: path), Int(size), rgba) ? 1 : 0
    }
)
if CommandLine.arguments.contains("--disable-extension") {
    // The proxy and filter are one system-wide configuration, so turning them off affects every
    // user. Gate it to administrators, or any local user could disable another's enforcement.
    guard isAdmin() else {
        FileHandle.standardError.write(Data("--disable-extension needs an administrator account\n".utf8))
        exit(1)
    }
    Extension.shared.disableAll()
    Extension.shared.waitForStop(timeout: 10)
    exit(0)
}
// CLI mode: `NetWarden <command>` or `NetWarden --json|--config-dir … <command>`.
if let first = CommandLine.arguments.dropFirst().first,
   !first.hasPrefix("-") || first == "--json" || first.hasPrefix("--config-dir") {
    var cliCode: Int32 = 0
    Extension.shared.probe {
        Thread {
            cliCode = netwarden_cli(shim, CommandLine.argc, CommandLine.unsafeArgv)
            // Queued after any stop() the CLI posted, so the rules are dropped before we exit.
            DispatchQueue.main.async { CFRunLoopStop(CFRunLoopGetMain()) }
        }.start()
    }
    // Not dispatchMain(): the heartbeat Timer needs the main run loop. The port keeps it alive.
    RunLoop.main.add(Port(), forMode: .default)
    CFRunLoopRun()
    Extension.shared.waitForStop()
    exit(cliCode)
}
let code = netwarden_main(shim)
Extension.shared.waitForStop()
exit(code)
