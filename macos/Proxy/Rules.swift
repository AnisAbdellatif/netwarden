// Per-app rules from the NetWarden app, shared by the proxy (speed limits) and the filter
// (blocking), which run in this one extension process.
import Darwin
import Foundation

struct AppRule {
    var denyIn = false, denyOut = false
    /// Bytes per second; 0 = no limit.
    var limitIn = 0.0, limitOut = 0.0
}

final class Rules {
    static let shared = Rules()
    private let lock = NSLock()
    private var rules: [String: AppRule] = [:]
    /// Opt-in (NETWARDEN_RELAY_ALL=1 for the app): relay every flow, so a limit also reaches open
    /// connections. Off by default: relaying everything conflicts with other proxies and VPNs.
    private var relayAll = false
    /// Held weakly: a pair lives while some flow relays with it, then its entry is pruned.
    private struct Pair { weak var down: TokenBucket?; weak var up: TokenBucket? }
    private var buckets: [String: Pair] = [:]

    /// Lines of "deny_in\tdeny_out\tlimit_in\tlimit_out\tkey" (key = lowercased executable
    /// path), from `policy_text` in crates/netplatform/src/macos/mod.rs. Empty = no rules.
    func update(_ text: String) {
        var new: [String: AppRule] = [:]
        var all = false
        for line in text.split(separator: "\n") {
            if line == "relay_all" { all = true; continue }
            let f = line.split(separator: "\t", maxSplits: 4, omittingEmptySubsequences: false)
            guard f.count == 5 else { continue }
            new[String(f[4])] = AppRule(denyIn: f[0] == "1", denyOut: f[1] == "1",
                                        limitIn: Double(f[2]) ?? 0, limitOut: Double(f[3]) ?? 0)
        }
        lock.lock(); defer { lock.unlock() }
        rules = new
        relayAll = all
        // Flows already being relayed keep their bucket; a removed limit makes it unlimited.
        for (key, b) in buckets {
            b.down?.setRate(new[key]?.limitIn ?? 0)
            b.up?.setRate(new[key]?.limitOut ?? 0)
        }
    }

    /// The rule for the process behind an audit token, if its app has one.
    func rule(for token: Data?) -> (key: String, rule: AppRule)? {
        lock.lock(); let empty = rules.isEmpty; lock.unlock()
        guard !empty, let key = Self.key(token) else { return nil }
        lock.lock(); defer { lock.unlock() }
        return rules[key].map { (key, $0) }
    }

    /// Whether a new flow of this app goes through the relay: only apps with a speed limit, unless relay-all is on.
    func shouldRelay(_ key: String) -> Bool {
        lock.lock(); defer { lock.unlock() }
        if relayAll { return true }
        guard let r = rules[key] else { return false }
        return r.limitIn > 0 || r.limitOut > 0
    }

    /// The app's shared download and upload buckets: all its flows draw from the same limit.
    func buckets(for key: String) -> (down: TokenBucket, up: TokenBucket) {
        lock.lock(); defer { lock.unlock() }
        if let p = buckets[key], let down = p.down, let up = p.up { return (down, up) }
        let b = (down: TokenBucket(), up: TokenBucket())
        b.down.setRate(rules[key]?.limitIn ?? 0)
        b.up.setRate(rules[key]?.limitOut ?? 0)
        buckets = buckets.filter { $0.value.down != nil }
        buckets[key] = Pair(down: b.down, up: b.up)
        return b
    }

    /// Same key as `app_key` on the Rust side: the lowercased executable path.
    static func key(_ token: Data?) -> String? {
        guard let token, token.count == MemoryLayout<audit_token_t>.size else { return nil }
        var t = token.withUnsafeBytes { $0.loadUnaligned(as: audit_token_t.self) }
        var buf = [CChar](repeating: 0, count: 4096) // PROC_PIDPATHINFO_MAXSIZE
        // By audit token, not pid: fails rather than naming another process if the pid was reused.
        guard proc_pidpath_audittoken(&t, &buf, UInt32(buf.count)) > 0 else { return nil }
        return String(cString: buf).lowercased()
    }
}

/// Paces bytes to a rate. Callers take what they pass on and wait the returned time; going
/// into debt makes later callers (other flows of the same app) wait for it too.
final class TokenBucket {
    private let lock = NSLock()
    private var rate = 0.0, tokens = 0.0
    private var last = Date()

    func setRate(_ r: Double) {
        lock.lock(); rate = r; lock.unlock()
    }

    /// Seconds to wait before passing `n` bytes on; 0 when unlimited.
    func take(_ n: Int, now: Date = Date()) -> TimeInterval {
        lock.lock(); defer { lock.unlock() }
        guard rate > 0 else { tokens = 0; last = now; return 0 }
        tokens = min(rate * 0.25, tokens + now.timeIntervalSince(last) * rate) // 0.25 s burst
        last = now
        tokens -= Double(n)
        return tokens >= 0 ? 0 : -tokens / rate
    }

    /// Takes `n` bytes and runs `work` on `queue` once they are paid for. Waits in short steps
    /// that follow rate changes, so a raised or removed limit releases waiting flows at once.
    func pace(_ n: Int, on queue: DispatchQueue, _ work: @escaping () -> Void) {
        let secs = take(n)
        wait(secs, at: currentRate, on: queue, work)
    }

    private var currentRate: Double {
        lock.lock(); defer { lock.unlock() }
        return rate
    }

    private func wait(_ secs: TimeInterval, at r0: Double, on queue: DispatchQueue, _ work: @escaping () -> Void) {
        let r = currentRate
        let left = r > 0 ? secs * r0 / r : 0 // the same bytes owed, at the current rate
        guard left > 0 else { return queue.async(execute: work) }
        let step = min(left, 0.25)
        queue.asyncAfter(deadline: .now() + step) { self.wait(left - step, at: r, on: queue, work) }
    }
}
