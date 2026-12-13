# NetWarden

A per-app network monitor, firewall and bandwidth limiter for Windows, macOS and Linux, written in Rust with [egui](https://github.com/emilk/egui).

NetWarden lists every app with network connections and shows its download and upload rates, usage totals and a live traffic chart. It can block apps and limit their speed.

## Features

- **Activity:** per-app rates, totals and connections, with Internet and local-network traffic counted separately.
- **Blocker:** allow or deny an app's incoming or outgoing connections, using the Windows Filtering Platform (Windows), a network content filter (macOS) or nftables (Linux).
- **Limiter:** per-app download and upload speed limits, using the WinDivert packet driver (Windows), a transparent proxy (macOS) or the kernel's traffic control (Linux).
- **Traffic chart:** the last 2, 10 or 20 minutes, kept across restarts.
- **Status page:** shows whether monitoring, blocking and limiting are available on this computer, and runs network checks every minute: loopback, internet, IPv6, DNS, a web request (catches captive portals and stalled traffic), the system proxy, DNS servers, other network extensions and VPNs, and on macOS the extension's relay health (connection loops, many failures, running out of sockets). A failing check shows in the status bar. **Save report** writes the checks, the network setup, NetWarden's recent logs and crash reports to a text file to send to a developer; one is also saved when a check starts failing (at most every 10 minutes) and when NetWarden crashes. Reports go to the `reports` folder in the settings folder (newest 20 kept); they list your apps and the addresses they connect to, so read one before sharing it. `netwarden-cli doctor [--report]` does the same from a terminal.

## Requirements

### Windows

- Windows 10 or 11, 64-bit.
- Administrator rights for monitoring, blocking and limiting. NetWarden asks for them (through UAC) when it starts. If you decline, it runs in limited mode and only lists apps.
- For speed limits: the official 64-bit [WinDivert](https://reqrypt.org/windivert.html) 2.2 files (`WinDivert.dll` and the signed `WinDivert64.sys`), placed next to `netwarden.exe` or in a `WinDivert` subfolder. WinDivert is not included in this repository.

### macOS

- macOS 13 or later.
- NetWarden.app must be in `/Applications`. On first launch, macOS asks you to allow its network extension (System Settings → General → Login Items & Extensions → Network Extensions), then to allow the proxy and content-filter configurations. No administrator rights are needed.
- The extension runs from boot and keeps running when NetWarden is closed, so it covers connections opened earlier; rules apply only while NetWarden is open (after a crash they are dropped within 30 seconds). To switch it off: `/Applications/NetWarden.app/Contents/MacOS/NetWarden --disable-extension` (the next launch turns it on again), or System Settings → Network → VPN & Filters. To remove it completely: `/Applications/NetWarden.app/Contents/MacOS/NetWarden uninstall`, then move NetWarden.app to the Trash (`brew uninstall --cask netwarden` does both steps itself, as of the next release; add `--zap` to delete settings too). On Windows and Linux: `netwarden-cli uninstall` (admin / root), then delete the program.
- It relays all TCP and UDP traffic, which conflicts with other apps that do the same, such as AdGuard in network-extension mode: turn one of them off. AdGuard in automatic-proxy mode works next to it.
- Limits and blocks cover connections opened after the extension started. UDP (QUIC) is paced by holding packets back, so it is less smooth than TCP. A blocked app can still resolve names, but its connections fail.

### Linux

- A recent kernel (5.x or later) with nftables, and the `nft`, `tc` and `ip` tools (packages `nftables` and `iproute2`). No drivers or other components.
- Root for blocking, limiting and seeing every program's traffic. NetWarden asks for it through polkit (the desktop's password dialog, `pkexec`) when it starts; without polkit, start it with `sudo`. If you decline, it runs in limited mode: it counts only your own programs, and UDP traffic (QUIC) and other users' programs show as one **Other traffic** row.
- As root, rules apply to connections that are already open too. They stop 30 seconds after NetWarden stops responding, and are removed when it exits.
- App icons and names come from the desktop's menu entries (`.desktop` files); apps with SVG-only icons show none.
- Dock and task-switcher icon (Wayland matches the window to a menu entry; the bare binary has none): put the binary on your `PATH`, then `install -Dm644 assets/netwarden.desktop ~/.local/share/applications/netwarden.desktop` and `install -Dm644 assets/icon-linux.png ~/.local/share/icons/hicolor/256x256/apps/netwarden.png`. X11 shows the icon without this.

## Usage

- **Block an app:** open Rule List, pick an app, choose **Deny**, select **Both**, and add the rule. Make sure **Blocker** is on in the toolbar. The rule applies to Windows' connection authorization; it may not close connections that are already open.
- **Limit an app:** in Rule List, pick **Speed limit**, a direction and a rate. Make sure **Limiter** is on. The limiter covers non-loopback TCP and UDP traffic that NetWarden can match to the app. See Status if the driver cannot start.
- **Undo a rule:** uncheck or delete it in Rule List. Rules are saved for the next launch, but they are not enforced while NetWarden is closed. A rule can be saved even if Windows cannot apply it; check Rule List and Status for warnings.

**Settings → General** controls the menu bar (macOS) or tray (Windows and Linux). On macOS, click ↓↑ or the live rates to open the menu. On Windows and Linux, hover for rates and right-click for the menu. Linux requires a StatusNotifierItem host, such as a desktop AppIndicator extension.

**Keep running when the window closes** is off by default. When enabled with the tray, closing hides the window and login launches start hidden. Use **Show NetWarden** to restore it or **Quit NetWarden** to stop monitoring. In General you can also turn off new-app alerts and quota alerts (80% and 100%).

Settings, rules, totals and the window size are kept in `%APPDATA%\NetWarden` on Windows, `~/Library/Application Support/NetWarden` on macOS and `~/.config/netwarden` on Linux (the polkit relaunch keeps using yours).

## Command line

`netwarden-cli` edits rules and enforces them without the window, with the same rules file and backends as the app (full reference: [docs/CLI.md](docs/CLI.md)). Windows: `netwarden-cli.exe` next to `netwarden.exe`. macOS: the app ships a `netwarden-cli` command; put it on your PATH once:

```sh
sudo mkdir -p /usr/local/bin
sudo ln -sf /Applications/NetWarden.app/Contents/Resources/netwarden-cli /usr/local/bin/netwarden-cli
```

It runs the app's own binary, which holds the extension rights. Linux: `netwarden-cli` next to `netwarden`; `run` needs `sudo` (add `--config-dir ~/.config/netwarden` to use your own rules rather than root's).

```
netwarden-cli status
netwarden-cli rules add limit /Applications/Safari.app/Contents/MacOS/Safari down 500KB
netwarden-cli rules add block curl out
netwarden-cli rules list
netwarden-cli doctor --report  # network checks; --report also saves a report to send
netwarden-cli rules rm 3
netwarden-cli run            # enforce headless until Ctrl-C (not while the app is open)
```

Rule edits take effect within a second in a running app or `run`. Add `--json` for machine output.

## Build

```sh
cargo build --release
cargo test --workspace
```

`cargo run -- --screenshot out.png` starts without asking for admin rights, captures the window to a PNG and exits. In this mode no rules are applied and no counters are saved. Set `NETWARDEN_SHOT_OPTIONS=<0-3>` to capture the Settings dialog on that page.

On Linux, `scripts/linux-e2e.sh` checks blocking, limits, UDP counting and the 30-second timeout for real, inside a network namespace, without root: `cargo build -p netcli && unshare -Urn --fork bash scripts/linux-e2e.sh`.

On macOS, `cargo run` monitors traffic but cannot block or limit: those need the app bundle and its extension. With Xcode, [XcodeGen](https://github.com/yonaskolb/XcodeGen) and an Apple developer account (set the team in `macos/project.yml`):

```sh
macos/build.sh      # development build, installed into /Applications
macos/release.sh    # Developer ID build, notarized (see the script's header for setup)
swiftc macos/Proxy/Rules.swift macos/tests/main.swift -o /tmp/t && /tmp/t   # extension self-check
```

Extension logs: `log show --info --last 5m --predicate 'subsystem == "me.anisabdellatif.netwarden.proxy"'`.

Android (work in progress, design in [android/PLAN.md](android/PLAN.md)): needs JDK 21, the Android SDK with NDK r30 (`ANDROID_HOME` or `android/local.properties`), `rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android` and `cargo install cargo-ndk`. Pass `-Pnetwarden.abis=arm64-v8a` for quicker builds. Release builds (`./gradlew :app:assembleRelease`) are signed with the `NETWARDEN_*` variables, else the debug key. Gradle builds the Rust library and its Kotlin bindings itself:

```sh
cd android && ./gradlew :app:installDebug   # arm64 phone or emulator
```

If Windows denies access when Cargo tries to replace `netwarden.exe`, close any open NetWarden window and build again.

## CI

`.github/workflows/build.yml` runs the tests and builds on Windows, macOS and Linux for every push and pull request; the Linux job also runs `scripts/linux-e2e.sh` as root. Artifacts: `netwarden-windows` (`netwarden.exe`, `netwarden-cli.exe`), `netwarden-linux` (`netwarden`, `netwarden-cli`) and, once signing is set up, `netwarden-macos` (`NetWarden.zip`, signed with Developer ID for team N93HJMG7W4 and notarized by `macos/release.sh`). Until then, and for pull requests, macOS is built unsigned as a compile check.

One-time signing setup (account holder):

1. Create a **Developer ID Application** certificate: Xcode → Settings → Accounts → Manage Certificates → + → Developer ID Application. Export it from Keychain Access as `DeveloperID.p12` with a password.
2. Create an App Store Connect API key with the **Admin** role (App Store Connect → Users and Access → Integrations → Team Keys). Download `AuthKey_<id>.p8`; note the key ID and issuer ID. It notarizes in CI; `macos/asc.py profiles` also uses it to create the Developer ID provisioning profiles committed in `macos/profiles/` (needed again only when the certificate changes).
3. Store them as repository secrets:

```sh
base64 -i DeveloperID.p12 | gh secret set MACOS_CERT_P12
gh secret set MACOS_CERT_PASSWORD          # prompts for the .p12 password
gh secret set ASC_KEY_P8 < AuthKey_XXXXXXXXXX.p8
gh secret set ASC_KEY_ID --body XXXXXXXXXX
gh secret set ASC_ISSUER_ID --body xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx
```

Then delete the local `.p12` and `.p8` copies (or keep them somewhere safe), and re-run the workflow.

## Layout

| Path | Contents |
|---|---|
| `crates/netcore` | Platform-independent logic: rules, rate meters, traffic history, the speed-limit scheduler, units, and the `NetBackend` trait. |
| `crates/netplatform` | OS code behind `NetBackend`. Windows: ETW monitoring, WFP blocking, WinDivert limiting, IP Helper connection tables, process icons and names. macOS: `nettop` monitoring, network interfaces, app icons and names through the Swift shim. Linux: sock_diag monitoring, nftables + NFQUEUE blocking and UDP counting, tc/ifb limiting, app icons and names from `.desktop` files, polkit relaunch. Other systems get a stub backend. |
| `src` | The egui desktop interface. |
| `assets` | Logo sources (`icon*.svg`) and the rendered icons; `scripts/icons.sh` regenerates the PNG, ICO and `macos/NetWarden/AppIcon.icns`. |
| `macos` | The macOS app bundle: Swift entry point (`NetWarden/`), the network extension with the speed-limit proxy and blocking filter (`Proxy/`), XcodeGen spec and build scripts. |

## Updates

The app checks GitHub Releases daily. macOS (Homebrew): "Update" runs `brew upgrade --cask netwarden` and relaunches; the network extension is replaced without a new approval (the build number grows with every release). Windows and Linux: the new binaries are downloaded in the background, verified against an ed25519 signature, and swapped in on "Restart to update"; the app is already elevated, so there is no second prompt. The release job signs them with the `UPDATE_SIGN_KEY` secret (PEM of an Ed25519 private key); the matching public key is `PUBKEY` in `src/ui/update.rs`. Without the secret those assets aren't published and the banner opens the release page instead. Make a key pair with `openssl genpkey -algorithm ed25519`; the public key is the last 32 bytes of `openssl pkey -pubout -outform DER`.

### Beta builds

Development happens on `dev`. Every push to `dev` that passes CI is built, signed and notarized as `X.Y.(Z+1)-beta.<run number>` (above the latest stable tag) and published as a GitHub **pre-release**; the Homebrew `netwarden@beta` cask is updated to it. Stable releases are `vX.Y.Z` tags on `main` (the `netwarden` cask; the two casks conflict). Betas are not "latest", so only apps with **Window ▸ Beta updates** switched on are offered them. Windows and Linux update themselves; macOS runs `brew upgrade --cask netwarden@beta`, or opens the release page if that cask isn't installed (`brew install --cask anisabdellatif/tap/netwarden@beta`). Switching back to stable doesn't downgrade: the next stable release above your version updates normally, and on macOS you move between the casks by hand.

Pushes to `dev` can use the signing secrets (the `release` environment allows the `dev` branch and `v*` tags), so restrict who can push to it.

## License

[MIT](LICENSE)
