# NetWarden CLI — SPEC

A command-line front end to the same engine, rules and OS backends as the GUI. Two goals:

1. **Headless use**: edit rules and enforce them without the window (`run`).
2. **Testing**: drive rules, policy, priority and the OS backends from scripts and `cargo test`, no GUI.

## Architecture

```
crates/netcore      shared logic (rules, engine, priority, units)      ← small additions (§4)
crates/netplatform  OS backends                                       ← config_dir() free fn (§4)
crates/netcli  NEW  lib: `pub fn main(args: Vec<String>) -> i32`      ← all CLI code
                    bin: `netwarden-cli` (src/main.rs: exit(netcli::main(env::args())))
netwarden (app)     depends on netcli; on macOS exports `netwarden_cli` for the bundle (§5)
```

No egui in `netcli`. New dependencies allowed: `clap` (derive), `ctrlc` (feature `termination`). Everything else from the workspace (serde_json is already used by netcore).

**Cross-platform by design**: one command name and syntax everywhere, `netwarden-cli`. All CLI code is OS-independent and talks only to `netcore` + `netplatform::create_backend`; OS differences stay in the backends (and on macOS in the bundle shim). Paths are accepted in the OS's form (`/` or `\`). Tests must pass on every OS (no hard-coded `/usr/bin/...` that only exists on Unix in assertions about the file system; paths are just strings to the rules). Unsupported systems get `NullBackend`: rule editing and `policy` work, backend commands report "unavailable".

Shipping: Windows `netwarden-cli.exe` next to `netwarden.exe`; macOS a `netwarden-cli` wrapper script that runs the bundle binary (§5); others the cargo binary.

Where enforcement works:

| Build | Monitoring | Blocking / limits / priority |
|---|---|---|
| `netwarden-cli` (cargo bin), Windows | yes (admin) | yes (admin) |
| `netwarden-cli` (cargo bin), macOS | yes | no: status shows the limiter/firewall unavailable (no Swift shim). Fine for logic tests |
| macOS bundle binary `NetWarden.app/Contents/MacOS/NetWarden <command>` | yes | yes, through the extension |
| `netwarden-cli` (cargo bin), Linux | yes (own processes; all as root) | yes (root) |

## 1. Command line

```
netwarden-cli [--config-dir DIR] [--json] <command>
```

- `--config-dir DIR` (or env `NETWARDEN_CONFIG_DIR`): where `rules.json` / `totals.json` live. Default = the GUI's (`netplatform::config_dir()`). Tests always pass a temp dir.
- `--json`: machine output on stdout (one JSON document; `monitor` and `run` print one JSON object per line). Human output otherwise.
- Errors: message on stderr, exit 1. Usage errors: exit 2 (clap's default).

### Rule editing (no backend, no admin; works while the GUI or `run` is running, see §3)

| Command | Effect |
|---|---|
| `rules list` | All rules: id, type, applies-to (same wording as the GUI: `Dir::data_label`, `FwAction::rule_label`), app name, path, value, enabled, weight |
| `rules add limit <app> <down\|up\|both> <rate>` | `RuleKind::Limit`; `down`=`Dir::In`, `up`=`Dir::Out`. Prints the new id |
| `rules add block <app> <in\|out\|both>` | `Firewall{Deny}`; `out` = internet access, `in` = incoming connections. Also sets `blocker_on = true` (as the GUI does) |
| `rules add allow <app> <in\|out\|both>` | `Firewall{Allow}` |
| `rules add priority <app> <low\|normal\|high\|critical>` | `RuleSet::set_priority` (replaces the app's priority rule) |
| `rules rm <id>...` | remove; unknown id = error, nothing changed |
| `rules enable <id>` / `rules disable <id>` | |
| `rules weight <id> <n>` | |
| `rules clear [<app>]` | remove all rules, or all of one app |
| `switch blocker on\|off`, `switch limiter on\|off` | `RuleSet.blocker_on` / `limiter_on` |
| `priority show` | mode and speeds |
| `priority mode <peak\|manual\|delay> [--down RATE] [--up RATE]` | `RuleSet.priority`; `manual` requires both speeds unless already set |
| `policy` | Print `RuleSet::policy()` (what the OS layer would get, without priority caps). Deterministic; the main hook for logic tests |

`<app>`: if it contains `/` or `\`, it is a path, used as is (`app_key` lowercases it). Otherwise it is a name, resolved in this order: (1) exact case-insensitive `app_name` of an existing rule; (2) one passive backend poll (`create_backend(BackendOptions{passive: true})`, `poll()`), matched on process name, exact then unique substring. Ambiguous → error listing candidates (name + path). Not found → error suggesting a full path. The rule's `app_name` = the process name (or the file name of the path).

`<rate>`: number + optional unit, case-insensitive, `/s` optional: `B`, `KB`, `MB`, `GB` (bytes, ×1024 like `ByteUnit`) and `bit`, `kbit`, `Mbit`, `Gbit`. No unit = bytes. Examples: `500KB/s`, `10Mbit`, `1.5MB`. Implemented as `netcore::units::parse_rate` reusing `ByteUnit` + `parse_limit`; same range check (1..=u32::MAX bytes/s).

### Backend commands

| Command | Effect |
|---|---|
| `status` | `BackendStatus` (platform, elevated, monitor/firewall/limiter states, limiter hint) and the config dir. Passive backend. Exit 0 even when features are unavailable |
| `doctor [--report]` | Network checks (`netcore::doctor::network_checks`: loopback, internet by IP, IPv6, DNS, a plain HTTP request to `connectivitycheck.gstatic.com/generate_204`), the OS setup (`netplatform::system_checks`: system proxy, DNS servers, other network extensions, VPNs on macOS; DNS servers on Linux) and the backend's own `NetBackend::checks` (macOS: the extension's relay health, only in the app process, which gets it with each heartbeat reply). `--report` also saves `<config_dir>/reports/report-<UTC time>.txt` (`netcore::doctor::report`: checks, backend status, `netplatform::diagnostics` raw sections such as the proxy/DNS/routes setup, the extension log of the last 10 min and crash reports) and prints its path on stderr. Exit 1 when a check fails |
| `apps [--all]` | Polls twice, 1 s apart (passive). Per app: name, path, download/s, upload/s, connections, effective rules. Active apps only unless `--all`. Sorted by total rate |
| `monitor [--interval SECS] [--count N] [--app <app>]` | Passive engine (`Engine::new(backend, read_only = true)`); prints the active apps each tick (human: a refreshing table is NOT needed, plain blocks separated by a blank line are fine). `--count` stops after N ticks |
| `uninstall [--yes] [--keep-data]` | `NetBackend::uninstall` (passive backend), then deletes the known files of the config dir (`rules.json`, `totals.json`, `views.json`, `window-size.json`, `ui.json`, `enforcer.lock`; `netplatform::uninstall`; the dir only if empty) unless `--keep-data`; prints the program's path for you to delete. Asks `[y/N]` without `--yes` (`--json` requires it). Windows: stops and deletes the `WinDivert` driver service (admin). macOS: removes the proxy and filter configs and deactivates the system extension (`MacShim.uninstall`, administrator approval; run as `NetWarden uninstall`, the cargo bin has no shim). Linux: root; deletes a crashed run's nftables table, ifb devices and tc filters |
| `run [--duration SECS]` | **Headless enforcement.** Takes the enforcer lock (§3), non-passive backend, `Engine::new(backend, false)`, ticks until Ctrl-C/SIGTERM or `--duration`. Prints a line every 10 s (and each time rules change on disk): active apps with rates, priority caps, status changes. On exit: `engine.shutdown()` (saves; backend drops the rules). Windows: if not elevated, error "run from an administrator terminal" (never relaunches through UAC); Linux: "run as root (sudo)" |

## 2. Output

Human: aligned plain text, rates via `units::format_rate(bytes, bits = false)`. JSON field names: snake_case, rates in bytes/s as numbers, keys = `AppKey`. Examples:

```
$ netwarden-cli rules list
ID  TYPE         APPLIES TO               APP       VALUE      STATE  WEIGHT
3   Speed limit  Download                 nw-stream 500 KB/s   on     0
4   Block        Block internet access    curl                 off    0
5   Priority     Download and upload      Orion     High       on     0

$ netwarden-cli --json policy
{"apps":[{"key":"/usr/bin/curl","path":"/usr/bin/curl","limit_in":null,"limit_out":null,"deny_in":false,"deny_out":true}]}
```

## 3. Running next to the GUI

- **Live rule edits**: `Engine::tick` checks `rules.json`'s modification time each tick; when it changed and the change isn't the engine's own save, it reloads the rules and calls `apply_policy()`. So `rules add …` takes effect within a second in a running GUI or `run`, and the GUI's periodic save no longer overwrites CLI edits.
- **Atomic writes**: rules are written to `rules.json.tmp` then renamed (CLI and engine).
- **One enforcer**: an exclusive lock on `<config_dir>/enforcer.lock` via `std::fs::File::try_lock` (std, Rust ≥ 1.89; released when the process dies). The GUI and `run` both try it at start. If it's held: `run` exits 1 ("NetWarden is already enforcing rules (the app or another netwarden run)"); the GUI starts in watch-only mode (`read_only` engine + passive backend) and shows that in its status notice. Monitoring commands never take it.

## 4. Shared-code changes (netcore / netplatform)

- `netplatform::config_dir() -> PathBuf`: `NETWARDEN_CONFIG_DIR` if set, else the per-OS dir (macOS `~/Library/Application Support/NetWarden`, Windows `%APPDATA%\NetWarden`, others `$XDG_CONFIG_HOME|~/.config/netwarden`). Both backends' `NetBackend::config_dir` return it.
- `netcore::rules`: `RuleSet::load(path) -> Result<RuleSet, String>` (missing file = default), `RuleSet::save(&self, path) -> Result<(), String>` (atomic). `Engine::load/save` use them.
- `Engine`: `pub fn with_config_dir(backend, read_only, dir)` constructor (CLI `--config-dir`); `new` keeps its signature and uses the backend's dir. External-change reload as in §3, with a unit test (write the file from outside, tick a `NullBackend`/test backend engine, rules updated). Enforcer lock: `netcore::engine::EnforcerLock::acquire(dir) -> Result<EnforcerLock, String>`.
- `netcore::units::parse_rate(text) -> Result<u32, LimitError>` with unit tests for every unit and bad input.
- `FwAction`, `Dir`, `RuleKind`, `Priority`, `CapacityMode` already derive Serialize; `AppPolicy`/`Policy` get `Serialize`.

## 5. macOS bundle

- `src/lib.rs`: `#[no_mangle] extern "C" fn netwarden_cli(shim: MacShim, argc: i32, argv: *const *const c_char) -> i32` → `set_mac_shim(shim); netcli::main(args)`.
- `Shim.h`: declare it. `main.swift`: if `CommandLine.arguments.count > 1` and the first argument doesn't start with `-`, run CLI mode: call `netwarden_cli` on a background `Thread` (the extension calls need the main queue), main thread `dispatchMain()`; when it returns, on the main queue `Extension.shared.waitForStop()` then `exit(code)`. Commands that don't create a non-passive backend must not activate the extension (passive backends already skip `activate`).
- A wrapper so `netwarden-cli` works from a terminal with the same syntax as on Windows (a symlink may break bundle lookup): `macos/netwarden-cli`, shipped as `NetWarden.app/Contents/Resources/netwarden-cli`; it execs `../MacOS/NetWarden "$@"` relative to its resolved path. README: symlink it into `/usr/local/bin`.

## 6. Acceptance

1. `cargo test --workspace` passes, including new tests: `parse_rate`, `RuleSet` load/save round trip, engine reload on external edit, enforcer lock exclusivity, and `crates/netcli/tests/cli.rs` running the binary (`env!("CARGO_BIN_EXE_netwarden-cli")`) with a temp `--config-dir`: add limit/block/allow/priority by path → `rules list --json` and `policy --json` show them; `rm`, `enable/disable`, `switch`, `priority mode` round-trip; bad rate → exit 1; unknown id → exit 1.
2. `cargo check --workspace --target x86_64-pc-windows-msvc` passes.
3. `cargo build` + `macos/build.sh` pass; the GUI behaves as before.
4. macOS live (bundle binary): `status` shows the extension running; `rules add limit <nw-stream path> down 500KB` while `run` runs → `macos/tests/stream.sh` drops to ~500 KB/s within 2 s; `rules rm` → back to full speed; Ctrl-C on `run` → rules dropped (stream back to full speed). Same edit with the GUI open instead of `run` → GUI applies it. Starting `run` with the GUI open → exit 1 with the lock message.
5. docs/PLATFORMS.md and README mention the CLI.
