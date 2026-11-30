# Windows ARM64: upload-only speed limiter via Policy-based QoS

**Summary.** Give Windows on ARM64 a reduced speed limiter (upload/egress only) using the built-in Policy-based QoS, since the current limiter can't run there.

## Why

The limiter (`crates/netplatform/src/windows/divert.rs`) uses **WinDivert**, which needs the kernel driver `WinDivert64.sys`. That driver is **x64-only** and there is no signed ARM64 build (signing someone else's driver isn't possible without their source; attestation-signing an ARM64 `.sys` would be on the WinDivert author). So on Windows ARM64 `netwarden-cli status` reports `limiter unavailable (watch-only mode)`.

Blocking is **not** affected — it uses WFP (`wfp.rs`, `FwpmEngineOpen0` + ALE layers), which needs no custom driver and works on ARM64. Monitoring (ETW / IP Helper) also works. The limiter is the only ARM64 gap.

## Approach

A second `Limiter` implementation behind the existing backend interface that, instead of pacing packets, manages a **Policy-based QoS** policy per limited app:

- Apply: write a per-exe policy with `ThrottleRateActionBitsPerSecond` (PowerShell `New-NetQosPolicy -AppPathNameMatchCondition <exe>`, or the registry under `HKLM\SYSTEM\CurrentControlSet\Services\Tcpip\QoS` / the policy store). NetWarden is already elevated.
- Update on rate change, remove on limit-removed, and **clean up on exit/crash** (same lease/watchdog discipline the WinDivert limiter uses — a leftover throttle policy must not outlive the app).
- Selection: gate to `#[cfg(target_arch = "aarch64")]`, or cleaner — use it as the fallback whenever `WdApi::load` fails (ARM64 becomes the main case, and an x64 box missing the driver benefits too).

## Known limitations (ship them honestly)

1. **Upload only.** Policy QoS throttles egress at the packet scheduler; there is **no download cap**. UI should show "upload limits only (ARM64)" and disable the download field, not imply parity.
2. **Coarser.** Static per-exe cap, not the live per-flow token bucket; no burst model.
3. Depends on the **QoS Packet Scheduler** being bound to the adapter (normally is on Win10/11).

## Open questions

- Does the pSched pacer honor the rate on a real ARM64 machine, and does it throttle loopback or only real NICs? **Must be tested on real ARM64 hardware — not trustworthy from the UTM VM.**
- Latency between writing the policy and it taking effect; any reboot/service-restart needed.
- Per-exe-path matching vs NetWarden's app key: confirm they line up (same path normalization).

## Alternatives considered

- **Ship an ARM64 WinDivert driver** — blocked on the WinDivert author publishing/attestation-signing one; not ours to do.
- **Custom WFP callout driver** for pacing — would need its own signed ARM64 driver (EV cert + Partner Center + attestation); heavier than this is worth.
- **Do nothing** — ARM64 keeps blocking + monitoring, no limiter. Acceptable fallback if the QoS route proves unreliable.
