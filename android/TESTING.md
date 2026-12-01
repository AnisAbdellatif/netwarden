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

### Emulator image (4 KB pages, slimmed with avdslim)
`netwarden37` uses `system-images;android-37.0;google_apis;arm64-v8a` (Google APIs, 4 KB pages, no Play Store).
The `ps16k` (16 KB page) images force a 4 GB RAM floor in QEMU and ignore `-lowram`, so daily testing avoids them.
`netwarden37-16k` (`android-37.1;google_apis_ps16k`) is kept for checking 16 KB page alignment of the native libraries
before a release: `AVD=netwarden37-16k emu.sh boot`.

Setup (once), with [avdslim](https://github.com/kdbhalala/avdslim) (`brew install kdbhalala/avdslim/avdslim`):
1. `avdmanager create avd -n netwarden37 -k "system-images;android-37.0;google_apis;arm64-v8a" -d pixel_5`. Use the SDK's
   `cmdline-tools/latest/bin/avdmanager`: `avdslim create` calls the Homebrew one, which doesn't see this SDK.
2. `avdslim tune-avd netwarden37` (1536 MB RAM, 256 MB heap, `-gpu host`, no audio or cameras), then set
   `fastboot.forceColdBoot=no` in `~/.android/avd/netwarden37.avd/config.ini`. tune-avd sets it to `yes`, which makes the
   emulator ignore `-snapshot` ("ignoring -snapshot option due to the use of -no-snapshot" in the log).
3. `emu.sh boot` (it passes `-lowram`), then `avdslim on emulator-5554`. This disables about 50 background packages,
   including TalkBack, sets the background process limit to 4, and turns sync and location off. It leaves Chrome and WebView
   alone. `avdslim off` undoes it.
4. Snapshot setup below. The slimmed guest state is saved in the snapshot.

### One-time snapshot setup (fast boots)
`boot` cold-boots until a quick-boot snapshot named `netwarden-ready` exists, then loads it read-only
(`-no-snapshot-save`, headless, `-lowram`, `-gpu host`, animations off). Create it once: `boot`, `install`, `launch`, finish
onboarding, grant VPN consent and usage access (`grant-usage`), font scale 1.0 (`reset`), night off (`mode light`), Wi-Fi on,
VPN stopped, then `emu.sh snapshot-save`. Re-save after changing the baseline. Save the snapshot from an emulator that `emu.sh boot` started: a snapshot taken under a different renderer silently fails to load
("different renderer configured" in `/tmp/emu-<avd>.log`) and the emulator cold-boots from disk instead. Verify with
`grep 'Successfully loaded' /tmp/emu-netwarden37.log`. `kill` waits until the device is gone.
Notes: the snapshot restores the saved screen state, so the app may show a spinner for a few seconds after boot; flows start with
`launchApp`. Android keeps VPN consent per package in the `ACTIVATE_VPN` appop, and it survives `pm clear`; approving another
VPN app (the flows' dummy app) resets it, so the in-app "Allow the local VPN" + system "Connection request" dialogs can reappear.
`vpn status` checks for a `tun<N>` interface (`dumpsys connectivity` also matches `NOT_VPN`, so it is not usable).

### Animations
`boot` turns animations off (`anim off`). Toggle manually with `emu.sh anim on|off`; the screenshot
tests do not need this.

## Maestro flows
`flows/` holds the device flows (one YAML per area, plus `flows/README.md`). They start from the `netwarden-ready`
snapshot with the debug build installed: `emu.sh boot && emu.sh install && flows/run.sh`. See `flows/README.md`.
