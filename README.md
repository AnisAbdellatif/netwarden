# NetWarden

A per-app network monitor, firewall and bandwidth limiter for Windows and macOS, written in Rust with [egui](https://github.com/emilk/egui).

NetWarden lists every app with network connections and shows its download and upload rates, usage totals and a live traffic chart. It can block apps and limit their speed.

## Features

- **Activity:** per-app rates, totals and connections, with Internet and local-network traffic counted separately.
- **Blocker:** allow or deny an app's incoming or outgoing connections, using the Windows Filtering Platform (Windows) or a network content filter (macOS).
- **Limiter:** per-app download and upload speed limits, using the WinDivert packet driver (Windows) or a transparent proxy (macOS).
- **Traffic chart:** the last 2, 10 or 20 minutes, kept across restarts.
- **Status page:** shows whether monitoring, blocking and limiting are available on this computer.

## Requirements

### Windows

- Windows 10 or 11, 64-bit.
- Administrator rights for monitoring, blocking and limiting. NetWarden asks for them (through UAC) when it starts. If you decline, it runs in limited mode and only lists apps.
- For speed limits: the official 64-bit [WinDivert](https://reqrypt.org/windivert.html) 2.2 files (`WinDivert.dll` and the signed `WinDivert64.sys`), placed next to `netwarden.exe` or in a `WinDivert` subfolder. WinDivert is not included in this repository.

### macOS

- macOS 13 or later.
- NetWarden.app must be in `/Applications`. On first launch, macOS asks you to allow its network extension (System Settings → General → Login Items & Extensions → Network Extensions), then to allow the proxy and content-filter configurations. No administrator rights are needed.
- The extension runs from boot and keeps running when NetWarden is closed, so it covers connections opened earlier; rules apply only while NetWarden is open (after a crash they are dropped within 30 seconds). To switch it off: `/Applications/NetWarden.app/Contents/MacOS/NetWarden --disable-extension` (the next launch turns it on again), or System Settings → Network → VPN & Filters.
- It relays all TCP and UDP traffic, which conflicts with other apps that do the same, such as AdGuard in network-extension mode: turn one of them off.
- Limits and blocks cover connections opened after the extension started. UDP (QUIC) is paced by holding packets back, so it is less smooth than TCP. A blocked app can still resolve names, but its connections fail.

## Usage

- **Block an app:** open Rule List, pick an app, choose **Deny**, select **Both**, and add the rule. Make sure **Blocker** is on in the toolbar. The rule applies to Windows' connection authorization; it may not close connections that are already open.
- **Limit an app:** in Rule List, pick **Speed limit**, a direction and a rate. Make sure **Limiter** is on. The limiter covers non-loopback TCP and UDP traffic that NetWarden can match to the app. See Status if the driver cannot start.
- **Undo a rule:** uncheck or delete it in Rule List. Rules are saved for the next launch, but they are not enforced while NetWarden is closed. A rule can be saved even if Windows cannot apply it; check Rule List and Status for warnings.

Settings, rules, totals and the window size are kept in `%APPDATA%\NetWarden` on Windows and `~/Library/Application Support/NetWarden` on macOS.

## Command line

`netwarden-cli` edits rules and enforces them without the window, with the same rules file and backends as the app (full reference: [docs/CLI.md](docs/CLI.md)). Windows: `netwarden-cli.exe` next to `netwarden.exe`. macOS: copy `macos/netwarden-cli` onto your PATH (it runs `/Applications/NetWarden.app/Contents/MacOS/NetWarden`, which holds the extension rights).

```
netwarden-cli status
netwarden-cli rules add limit /Applications/Safari.app/Contents/MacOS/Safari down 500KB
netwarden-cli rules add block curl out
netwarden-cli rules list
netwarden-cli rules rm 3
netwarden-cli run            # enforce headless until Ctrl-C (not while the app is open)
```

Rule edits take effect within a second in a running app or `run`. Add `--json` for machine output.

## Build

```sh
cargo build --release
cargo test --workspace
```

`cargo run -- --screenshot out.png` starts without asking for admin rights, captures the window to a PNG and exits. In this mode no rules are applied and no counters are saved. Set `NETWARDEN_SHOT_OPTIONS=<0-10>` to capture the Options dialog on that page.

On macOS, `cargo run` monitors traffic but cannot block or limit: those need the app bundle and its extension. With Xcode, [XcodeGen](https://github.com/yonaskolb/XcodeGen) and an Apple developer account (set the team in `macos/project.yml`):

```sh
macos/build.sh      # development build, installed into /Applications
macos/release.sh    # Developer ID build, notarized (see the script's header for setup)
swiftc macos/Proxy/Rules.swift macos/tests/main.swift -o /tmp/t && /tmp/t   # extension self-check
```

Extension logs: `log show --info --last 5m --predicate 'subsystem == "me.anisabdellatif.netwarden.proxy"'`.

If Windows denies access when Cargo tries to replace `netwarden.exe`, close any open NetWarden window and build again.

## Layout

| Path | Contents |
|---|---|
| `crates/netcore` | Platform-independent logic: rules, rate meters, traffic history, the speed-limit scheduler, units, and the `NetBackend` trait. |
| `crates/netplatform` | OS code behind `NetBackend`. Windows: ETW monitoring, WFP blocking, WinDivert limiting, IP Helper connection tables, process icons and names. macOS: `nettop` monitoring, network interfaces, app icons and names through the Swift shim. Other systems get a stub backend. |
| `src` | The egui desktop interface. |
| `macos` | The macOS app bundle: Swift entry point (`NetWarden/`), the network extension with the speed-limit proxy and blocking filter (`Proxy/`), XcodeGen spec and build scripts. |

## License

[MIT](LICENSE)
