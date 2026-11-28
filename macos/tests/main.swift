// Self-check for TokenBucket and Rules.update: swiftc macos/Proxy/Rules.swift macos/tests/main.swift -o $TMPDIR/t && $TMPDIR/t
import Foundation

let t0 = Date()
let b = TokenBucket()
assert(b.take(1_000_000, now: t0) == 0, "unlimited never waits")
b.setRate(1000)
assert(b.take(100, now: t0 + 1) == 0, "within the 250 B burst")        // bucket refills to 250, 150 left
assert(abs(b.take(650, now: t0 + 1) - 0.5) < 1e-9, "500 B debt = 0.5 s")  // -500
assert(abs(b.take(0, now: t0 + 1.5)) < 1e-9, "debt repaid after 0.5 s")
assert(abs(b.take(250, now: t0 + 10)) < 1e-9, "burst capped at 0.25 s of rate")
assert(b.take(1, now: t0 + 10) > 0)

Rules.shared.update("0\t1\t500\t0\t/usr/bin/curl\nbad line\n")
let bk = Rules.shared.buckets(for: "/usr/bin/curl")
assert(bk.down.take(1000) > 0 && bk.up.take(1_000_000) == 0)
Rules.shared.update("")
assert(bk.down.take(1_000_000) == 0, "removed limit frees running flows")
print("ok")
