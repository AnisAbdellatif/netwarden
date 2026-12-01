# Android port plan

Goal: NetWarden on Android: per-app monitor, block and speed limit, reusing the Rust core
(`crates/netcore`: `Engine`, rules, shaper, units, zones) behind the existing `NetBackend` trait.
First milestone: a basic, testable UI. Polish comes later.

## Conventions (state of the art, Nov 2026)
| Area | Choice |
| --- | --- |
| Build | Gradle 9.9 wrapper, Kotlin DSL, version catalog `gradle/libs.versions.toml` |
| AGP | 9.5.x with **built-in Kotlin** (no `org.jetbrains.kotlin.android` plugin), Kotlin 2.4.21, `org.jetbrains.kotlin.plugin.compose` |
| SDK | `compileSdk` 37.1 (Compose BOM 2026.11.01 needs it), `targetSdk` 37, `minSdk` 29 (`getConnectionOwnerUid`) |
| JDK | 21 (`/opt/homebrew/opt/openjdk@21/libexec/openjdk.jdk/Contents/Home`) |
| UI | Jetpack Compose (BOM 2026.11.01), Material 3, dynamic color, `enableEdgeToEdge()`, single Activity |
| Navigation | Navigation 3 (`androidx.navigation3` runtime + ui): back stack is a `mutableStateListOf<Any>` of route objects, `NavDisplay` + `entryProvider` |
| State | `ViewModel` + `StateFlow`, `collectAsStateWithLifecycle`, coroutines; no DI framework (the `Application` holds the core) |
| Native | Rust `cdylib` built with `cargo ndk` (NDK r30, 16 KB pages by default), Kotlin bindings by **UniFFI 0.33** (proc macros, JNA) |
| ABIs | `arm64-v8a` only for now (phones + Apple Silicon emulator) |
| Service | `VpnService` as foreground service type `specialUse` (not `systemExempted`, which throws for normal VPN apps) |

SDK: `ANDROID_HOME=$HOME/Android/Sdk` (platforms;android-37.1, build-tools;37.0.0, ndk;30.0.16248370,
emulator, system image `android-37.1;google_apis_ps16k;arm64-v8a`). Rust targets `aarch64-linux-android`
installed; `cargo-ndk` 4.1 installed.

## How Android differs
No root, so other apps' traffic is only reachable through a **local VPN** (as NetGuard / RethinkDNS do):
Android routes every app's packets into our TUN fd; a user-space TCP/IP stack in Rust (`ipstack`)
terminates each flow and relays it over a normal socket. Our own app is excluded from the VPN
(`addDisallowedApplication(packageName)`), so relay sockets go straight out (no `protect()` needed).
This one mechanism gives all three features, like the macOS transparent proxy:
- **Monitor:** bytes counted per flow, flow owner = `ConnectivityManager.getConnectionOwnerUid` (Kotlin callback).
- **Block:** a flow whose app has `deny_out` is closed at once; open flows of a newly blocked app are cut.
- **Limit:** relay paced with `netcore::shaper::VirtualClock`, one per (app, direction), shared by its flows.

Inbound connections from the LAN do not pass through a VPN, so `deny_in` is not enforced; the UI offers
one "Block" switch that sets `Dir::Both`.

App identity: `ProcInfo.pid` = Android **uid**, `ProcInfo.path` = package name (so `app_key` = lower-cased
package), `ProcInfo.name` = app label. Shared uids use their first package. uid without package →
name `uid <n>`, path `uid:<n>`. Unknown owner (lookup returned -1) → uid 0 → path `system`, name `System`.

## Architecture
```
android/                         Gradle project (applicationId me.anisabdellatif.netwarden)
  app/src/main/kotlin/me/anisabdellatif/netwarden/
    NetWardenApp.kt              Application: creates NetCore(filesDir, AndroidShim), notification channel
    AndroidShim.kt               implements uniffi PlatformShim (owner uid, app label for uid)
    vpn/NetWardenVpnService.kt   VpnService: builds the TUN, hands fd to core, foreground notification
    ui/MainActivity.kt           Compose host, VPN consent launcher
    ui/MainViewModel.kt          polls core.snapshot() every second → StateFlow
    ui/AppsScreen.kt, ui/AppDetailScreen.kt, ui/theme/Theme.kt
crates/netandroid/               cdylib + UniFFI facade over netcore::Engine (Kotlin API below)
crates/uniffi-bindgen/           3-line bin that runs uniffi's CLI (generates Kotlin)
crates/netplatform/src/android/  AndroidBackend (NetBackend) + VPN relay
  mod.rs      AndroidShim trait, set_android_shim, start_vpn, stop_vpn, AndroidBackend
  state.rs    host-testable accounting/policy state (no tokio)  ← unit tests here
  vpn.rs      tokio runtime + tun + ipstack relay (android only)
```
Threads: one Rust tick thread calls `engine.tick()` every 250 ms (Engine throttles to 1 s); Kotlin only
reads snapshots and sends edits. Engine lives for the process (UI and VPN service share it), so
enforcement keeps running with the UI closed.

## Contracts
### netplatform (Rust, `crates/netplatform/src/android/`)
```rust
pub trait AndroidShim: Send + Sync {
    /// ConnectivityManager.getConnectionOwnerUid; protocol 6 = TCP, 17 = UDP; -1 if unknown.
    fn owner_uid(&self, protocol: i32, local: SocketAddr, remote: SocketAddr) -> i32;
    /// (package, label) for a uid, None if no package.
    fn app_for_uid(&self, uid: u32) -> Option<(String, String)>;
}
pub fn set_android_shim(shim: Arc<dyn AndroidShim>);   // OnceLock, like set_mac_shim
pub fn start_vpn(fd: i32) -> Result<(), String>;        // takes ownership of fd; error if already running
pub fn stop_vpn();                                      // idempotent; closes fd, ends all flows
```
Re-exported from `netplatform` under `#[cfg(target_os = "android")]`; `create_backend` returns `AndroidBackend`.
`AndroidBackend::status()`: platform "android", elevated true; monitor `Active` while the VPN runs else
`Unavailable("Start the VPN to see traffic")`; firewall/limiter `Active` when running and policy has a
deny / limit, `Idle` when running without, `Unavailable("Start the VPN")` when stopped.

### netandroid (Rust → Kotlin via UniFFI, package `uniffi.netandroid`)
```rust
#[derive(uniffi::Enum)] pub enum Direction { Down, Up, Both }            // → netcore::Dir In/Out/Both
#[derive(uniffi::Enum)] pub enum Feature { Active, Idle, NeedsAdmin, Unavailable { reason: String } }
#[derive(uniffi::Record)] pub struct AppInfo { pub package_name: String, pub label: String }
#[derive(uniffi::Record)] pub struct AppRow {
    pub key: String, pub name: String, pub package_name: String,      // = AppStats.path
    pub rate_down: f64, pub rate_up: f64,                              // bytes/s
    pub total_down: u64, pub total_up: u64, pub connections: u32, pub running: bool,
    pub blocked: bool,                                                 // effective_fw(key, Out) == Deny
    pub limit_down: Option<u32>, pub limit_up: Option<u32>,           // effective_limit (bytes/s)
}
#[derive(uniffi::Record)] pub struct Snapshot {
    pub apps: Vec<AppRow>,                       // sorted: rate_down+rate_up desc, then total desc
    pub rate_down: f64, pub rate_up: f64,        // engine.total_rate
    pub vpn_running: bool, pub monitor: Feature, pub firewall: Feature, pub limiter: Feature,
    pub blocker_on: bool, pub limiter_on: bool, pub last_error: Option<String>,
}
#[uniffi::export(with_foreign)]
pub trait PlatformShim: Send + Sync {
    fn owner_uid(&self, protocol: i32, local_ip: String, local_port: u16, remote_ip: String, remote_port: u16) -> i32;
    fn app_for_uid(&self, uid: u32) -> Option<AppInfo>;
}
#[derive(uniffi::Object)] pub struct NetCore { engine: Arc<Mutex<Engine>> }
#[uniffi::export] impl NetCore {
    #[uniffi::constructor] pub fn new(config_dir: String, shim: Arc<dyn PlatformShim>) -> Arc<Self>;
    pub fn start_vpn(&self, fd: i32) -> Result<(), CoreError>;   // CoreError: uniffi::Error, Message(String)
    pub fn stop_vpn(&self);
    pub fn snapshot(&self) -> Snapshot;
    pub fn set_blocked(&self, key: String, blocked: bool);       // set_fw(key, Both, Deny/None); blocking also turns blocker_on on
    pub fn set_limit(&self, key: String, dir: Direction, bytes_per_sec: Option<u32>); // None removes
    pub fn set_blocker_on(&self, on: bool);
    pub fn set_limiter_on(&self, on: bool);
    pub fn reset_totals(&self, key: Option<String>);
    pub fn save(&self);
}
#[uniffi::export] pub fn format_rate(bytes_per_sec: f64) -> String;   // netcore::units, bytes not bits
#[uniffi::export] pub fn format_bytes(bytes: f64) -> String;
#[uniffi::export] pub fn parse_rate(text: String) -> Option<u32>;      // "500KB" → bytes/s
```
Kotlin names follow UniFFI: `NetCore(configDir, shim)`, `core.snapshot().apps`, `row.rateDown`,
`Direction.DOWN`, `Feature.Unavailable(reason)`, `formatRate(x)`, `parseRate(s)`.

### VPN service (Kotlin)
- Manifest: `BIND_VPN_SERVICE` permission on the service, intent filter `android.net.VpnService`,
  `foregroundServiceType="specialUse"` + `PROPERTY_SPECIAL_USE_FGS_SUBTYPE`. Permissions: INTERNET,
  ACCESS_NETWORK_STATE, FOREGROUND_SERVICE, FOREGROUND_SERVICE_SPECIAL_USE, POST_NOTIFICATIONS,
  QUERY_ALL_PACKAGES (labels/icons of every app; allowed for firewall apps).
- Builder: session "NetWarden", address `10.111.222.1/30` and `fd00:6e77::1/126`, routes `0.0.0.0/0`
  and `::/0`, MTU 1500, DNS = underlying network's DNS servers (`LinkProperties.dnsServers` of the
  active network), fallback `1.1.1.1`; `addDisallowedApplication(packageName)`; non-blocking fd.
- `ACTION_START` / always-on (`null` intent or `SERVICE_INTERFACE` action): `startForeground` then
  `establish()`, `core.startVpn(pfd.detachFd())`. `ACTION_STOP` and `onRevoke`: `core.stopVpn()`,
  stop foreground, `stopSelf()`.

## Tasks
1. **Rust backend** (`netplatform::android`): state.rs + tests, vpn.rs relay, mod.rs backend.
2. **Rust facade** (`crates/netandroid`, `crates/uniffi-bindgen`, workspace members).
3. **Android build + service**: Gradle project, cargo/uniffi tasks, manifest, Application, shim, VPN service.
4. **Compose UI**: theme, activity, view model, apps list, app detail.
5. Integration: build APK, run on emulator, check monitor/block/limit by hand.

Done later: traffic chart, units (SI/IEC) setting, connections list with byte counts, NetworkStats fallback, x86_64 ABI, release signing (env-var keystore, debug fallback).
