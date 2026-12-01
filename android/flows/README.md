# Maestro flows (Android)

UI flows for the debug app on the `netwarden37` emulator. One YAML per area; shared steps live in `lib/`.

## Run
```
android/scripts/emu.sh boot                # headless, from the netwarden-ready snapshot (see ../TESTING.md)
android/flows/run.sh                       # all flows (starts/stops the adb bridge)
android/flows/run.sh android/flows/c-revoked.yaml
android/flows/run.sh --exclude-tags=cleared android/flows/   # skip flows that need cleared app data
```
`run.sh` is `python3 adb_bridge.py &` + `maestro test`; to run plain `maestro test android/flows/` yourself, start
`python3 android/flows/adb_bridge.py` first. Set `MAESTRO_CLI_NO_ANALYTICS=1`. Install the app first (`emu.sh install`).

## Why a bridge
Maestro has no shell access, so flows call `lib/adb.yaml` (`ADB: "shell svc wifi disable"`), which hits a localhost
HTTP helper (`adb_bridge.py`, 127.0.0.1:8765, only `shell|install|uninstall|exec-out|emu|logcat`). `ADB: "vpn on|off"`
waits for the VPN tun interface; `ADB: "build"` builds the dummy APK. Result is in `output.adb` / `output.adbRc`.

## Flows
| File | Area | Tags |
|---|---|---|
| `a-onboarding.yaml` | onboarding, notification prompt, VPN consent (from cleared data) | onboarding, cleared |
| `b-vpn-tile-notification.yaml` | start/stop, ongoing notification + Stop, quick-settings tile | vpn |
| `c-revoked.yaml` | another VPN takes over: banner + notification, Restart | vpn, revoke |
| `d-new-app-alert.yaml` | new app online alert, Block action | alerts |
| `e-backup-restore.yaml` | back up / restore rules via the file picker | backup |
| `f-conditions.yaml` | timed block chip, Wi-Fi rule, budget rule | conditions |
| `g-domains.yaml` | global and per-app (SNI) domain blocks, Chrome | domains |
| `h-widget.yaml` | home-screen widget state + toggle | widget |

Every flow except `a` starts with `lib/fresh.yaml`: `pm clear`, usage access, Wi-Fi on, onboarding. It does not touch
VPN consent (Android keeps it per package), so those flows need consent once (flow `a` or the snapshot).

## Dummy app
`dummy-app/` is a tiny APK (`me.anisabdellatif.dummy`, label "Dummy Net") built by `dummy-app/build.sh` (aapt2 + javac + d8,
no Gradle). It fetches `--es url`, shows `RESULT: OK <code>` / `RESULT: FAIL <exception>`, optionally repeats (`--ez loop true`)
and can take the VPN slot (`--ez vpn true`). Start it with `am start -S` so extras are re-read.

## Gotchas
- `launchApp` force-stops the app (cancels its notifications) and auto-grants permissions; use `stopApp: false` / `permissions: {all: unset}`.
- YAML: quote `"Off"`/`"On"` (booleans) and anything containing `: `.
- Maestro taps by text/content-desc; `On Wi‑Fi` uses a non-breaking hyphen, so use `On Wi.Fi`.
- The Rules screen has an Apps/Domains segment as well as the bottom nav; use `index: 1` for the nav.
- Chrome re-shows its error page for an identical URL; the domain flow uses distinct query strings.
- A blocked app's DNS can take ~30 s to fail; waits are generous.
