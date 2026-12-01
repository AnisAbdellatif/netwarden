# Testing the Android app

## Screenshot tests (JVM, no emulator)
Roborazzi + Robolectric render every screen with fixed fake data in five configs
(`phone`, `landscape`, `tablet`, `dark`, `font2` = font scale 2.0). Goldens live in
`app/src/test/screenshots/<screen>_<config>.png` and are committed.

```
./gradlew :app:verifyRoborazziDebug    # compare against goldens (fails on any pixel diff)
./gradlew :app:recordRoborazziDebug    # re-record after an intended UI change, then review the PNG diff
./gradlew :app:testDebugUnitTest       # all unit tests (runs the screenshot suite too)
```
A failed verify writes `*_compare.png` next to the actual image under `app/build/outputs/roborazzi/`.
The whole suite takes ~6 s of test time. To add a screen, add one `@Test fun x() = shoot("x") { ... }`
in `app/src/test/kotlin/.../ui/screenshots/ScreenshotTest.kt`.

The uniffi native lib is built for the host (`cargo build -p netandroid`, task `cargoHostBuild`) and found via
`jna.library.path`, so no device is needed. Needs `cargo` on PATH.

## Emulator: `scripts/emu.sh`
`SERIAL` picks a device (`adb -s`), `AVD` (default `netwarden37`), `SHOTS` (default `/tmp/nw`).

| Group | Commands |
|---|---|
| Lifecycle | `boot [--window]`, `kill`, `snapshot-save`, `install`, `launch`, `clear`, `reset` |
| Look | `shot <name> [maxdim]`, `ui` (compact element list), `ims` (keyboard shown/hidden) |
| Input | `tap [--index N] <text>`, `tapxy x y`, `type <text>`, `key <KEYCODE>`, `back` |
| Device state | `mode phone\|tablet\|medium\|landscape\|portrait\|dark\|light\|font <scale>`, `anim on\|off` |
| App | `vpn on\|off\|status`, `grant-usage`, `traffic [url]`, `logs [n]`, `notif`, `qs`, `collapse` |

`tap` matches exact text, then exact content-desc, then a case-insensitive substring; with several
matches it taps the first (use `--index`). `emu.sh --self-test` checks the parser against `scripts/fixtures/window_dump.xml`.

### One-time snapshot setup (fast boots)
`boot` cold-boots until a quick-boot snapshot named `netwarden-ready` exists, then loads it read-only
(`-no-snapshot-save`). Create it once: `boot`, `install`, `launch`, finish onboarding, grant VPN consent
and usage access (`grant-usage`), then `emu.sh snapshot-save`. Re-save after changing the baseline.

### Animations
`boot` turns animations off (`anim off`). Toggle manually with `emu.sh anim on|off`; the screenshot
tests do not need this.

## Maestro flows
A `flows/` directory with Maestro UI flows is coming; it will reuse the same snapshot and `emu.sh` state.
