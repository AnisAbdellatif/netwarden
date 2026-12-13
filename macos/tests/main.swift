// Self-check for TokenBucket and Rules.update: swiftc macos/Proxy/Rules.swift macos/tests/main.swift -o $TMPDIR/t && $TMPDIR/t
import Foundation

let t0 = ProcessInfo.processInfo.systemUptime
let b = TokenBucket()
assert(b.take(1_000_000, now: t0) == 0, "unlimited never waits")
b.setRate(1000)
assert(b.take(100, now: t0 + 1) == 0, "within the 250 B burst")        // bucket refills to 250, 150 left
assert(abs(b.take(650, now: t0 + 1) - 0.5) < 1e-9, "500 B debt = 0.5 s")  // -500
assert(abs(b.take(0, now: t0 + 1.5)) < 1e-9, "debt repaid after 0.5 s")
assert(abs(b.take(250, now: t0 + 10)) < 1e-9, "burst capped at 0.25 s of rate")
assert(b.take(1, now: t0 + 10) > 0)
assert(abs(b.take(0, now: t0 + 5) - b.take(0, now: t0 + 10)) < 1e-9, "backward now never adds extra delay")

let m = TokenBucket()
m.setRate(1000)
assert(m.take(250, now: t0 + 20) == 0)
assert(m.take(0, now: t0 + 15) == 0, "now < last never produces delay")

Rules.shared.update("0\t1\t500\t0\t/usr/bin/curl\nbad line\n")
let bk = Rules.shared.buckets(for: "/usr/bin/curl")
assert(bk.down.take(1000) > 0 && bk.up.take(1_000_000) == 0)
Rules.shared.update("")
assert(bk.down.take(1_000_000) == 0, "removed limit frees running flows")
Rules.shared.update("0\t0\t500\t0\t/usr/bin/curl\n")
assert(Rules.shared.buckets(for: "/usr/bin/curl").down === bk.down, "a live flow's buckets are shared")
assert(bk.down.take(1000) > 0, "a new limit reaches running flows")

// pace: waiting flows follow rate changes within one 0.25 s step.
func paced(_ n: Int, newRate: Double) -> TimeInterval {
    let b = TokenBucket(), q = DispatchQueue(label: "t"), done = DispatchSemaphore(value: 0)
    let start = ProcessInfo.processInfo.systemUptime
    b.setRate(1000)
    b.pace(n, on: q) { done.signal() }
    q.asyncAfter(deadline: .now() + 0.1) { b.setRate(newRate) }
    _ = done.wait(timeout: .now() + 5)
    return ProcessInfo.processInfo.systemUptime - start
}
assert(paced(10_000, newRate: 0) < 0.5, "removed limit releases a waiting flow")
assert(paced(10_000, newRate: 100_000) < 0.5, "raised limit shortens the wait")
assert(paced(1_250, newRate: 1000) > 0.9, "unchanged limit still waits")
print("ok")
