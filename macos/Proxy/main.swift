import Foundation
import NetworkExtension

// Relaying opens a socket per flow, so the default soft limit (256) lets any local process exhaust
// the extension's descriptors and deny relayed network to every user. Raise it to the hard cap.
// shortcut: no per-app relay cap, so a very high limit is still exhaustible; add one if abused.
var lim = rlimit()
if getrlimit(RLIMIT_NOFILE, &lim) == 0 {
    // Cap at OPEN_MAX (10240): the kernel rejects an unlimited rlim_max, and won't go higher anyway.
    lim.rlim_cur = min(lim.rlim_max, rlim_t(OPEN_MAX))
    setrlimit(RLIMIT_NOFILE, &lim)
}

autoreleasepool {
    NEProvider.startSystemExtensionMode()
}
dispatchMain()
