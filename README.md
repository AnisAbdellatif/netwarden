# NetWarden

A per-app network monitor, firewall and bandwidth limiter for Windows, written in Rust with [egui](https://github.com/emilk/egui).

NetWarden lists every app with network connections and shows its download and upload rates, usage totals and a live traffic chart. It can block apps and limit their speed.

## Features

- **Activity:** per-app rates, totals and connections, with Internet and local-network traffic counted separately.
- **Blocker:** allow or deny an app's incoming or outgoing connections, using the Windows Filtering Platform.
- **Limiter:** per-app download and upload speed limits, using the WinDivert packet driver.
- **Traffic chart:** the last 2, 10 or 20 minutes, kept across restarts.
- **Status page:** shows whether monitoring, blocking and limiting are available on this computer.

## Requirements

- Windows 10 or 11, 64-bit.
- Administrator rights for monitoring, blocking and limiting. NetWarden asks for them (through UAC) when it starts. If you decline, it runs in limited mode and only lists apps.
- For speed limits: the official 64-bit [WinDivert](https://reqrypt.org/windivert.html) 2.2 files (`WinDivert.dll` and the signed `WinDivert64.sys`), placed next to `netwarden.exe` or in a `WinDivert` subfolder. WinDivert is not included in this repository.

## Usage

- **Block an app:** open Rule List, pick an app, choose **Deny**, select **Both**, and add the rule. Make sure **Blocker** is on in the toolbar. The rule applies to Windows' connection authorization; it may not close connections that are already open.
- **Limit an app:** in Rule List, pick **Speed limit**, a direction and a rate. Make sure **Limiter** is on. The limiter covers non-loopback TCP and UDP traffic that NetWarden can match to the app. See Status if the driver cannot start.
- **Undo a rule:** uncheck or delete it in Rule List. Rules are saved for the next launch, but they are not enforced while NetWarden is closed. A rule can be saved even if Windows cannot apply it; check Rule List and Status for warnings.

Settings, rules, totals and the window size are kept in `%APPDATA%\NetWarden`.

## Build

```sh
cargo build --release
cargo test --workspace
```

`cargo run -- --screenshot out.png` starts without asking for admin rights, captures the window to a PNG and exits. In this mode no rules are applied and no counters are saved. Set `NETWARDEN_SHOT_OPTIONS=<0-10>` to capture the Options dialog on that page.

If Windows denies access when Cargo tries to replace `netwarden.exe`, close any open NetWarden window and build again.

## Layout

| Path | Contents |
|---|---|
| `crates/netcore` | Platform-independent logic: rules, rate meters, traffic history, the speed-limit scheduler, units, and the `NetBackend` trait. |
| `crates/netplatform` | OS code behind `NetBackend`. Windows: ETW monitoring, WFP blocking, WinDivert limiting, IP Helper connection tables, process icons and names. Other systems get a stub backend. |
| `src` | The egui desktop interface. |

## License

[MIT](LICENSE)
