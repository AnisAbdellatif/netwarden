# NetWarden SwiftUI prototype

Independent, read-only macOS 13+ app. It does not replace the shipping UI, install or manage the network extension, enforce rules, change configuration, or run a menu-bar process. No new dependencies.

## Build and open

From this worktree’s root on a Mac with Swift and Rust installed:

```sh
sh macos/SwiftUIPrototype/build.sh
open "macos/build/swiftui/NetWarden Prototype.app"
```

All Cargo and Swift build artifacts stay under ignored `macos/build/swiftui`. The script assembles and ad hoc signs this local prototype bundle. It never installs it or touches `/Applications`, entitlements, or the shipping Xcode build.

Compile and test Swift without building the helper:

```sh
swift build --package-path macos/SwiftUIPrototype --scratch-path macos/build/swiftui/swift
swift test --package-path macos/SwiftUIPrototype --scratch-path macos/build/swiftui/swift
```

`swift run` is not a supported live-feed launch: the app launches only its trusted helper at `Bundle.main.bundleURL/Contents/MacOS/netwarden-swiftui-feed`, with no shell or PATH fallback. Use the generated `.app` for live data. The helper is `cargo build --release -p netcli --bin netwarden-swiftui-feed`.

## Behavior

- Activity shows the actual last 60 seconds received: download above zero, upload below zero, one symmetric byte/second scale. Solid blue download and dashed orange upload have labeled current rates and VoiceOver descriptions. The per-app table is searchable by name/path; select a row for its path.
- Rules shows configured state, not enforcement. Rules and monitor failures have separate states.
- Status reports feed/monitor health and scope. No automatic reconnect; reopen a window to reconnect.
- Each window owns one helper, streams LF-delimited V1 NDJSON off the main actor, and stops/reaps its child on close, quit, or task cancellation. Incomplete frames are capped at 4 MiB. Telemetry is bounded to 60 seconds and 600 samples. Stderr is discarded and app paths are not logged.
- After 3 seconds without a frame, or on monitor failure/EOF/malformed data, the last good traffic freezes with a visible warning. Invalid rates show “Unavailable”; the chart omits them rather than substituting zero or bridging unavailable samples. History is never fabricated.

Chart colors: light download `#0059A6`, upload `#8B4800`; dark download `#479BF1`, upload `#CB7E27`. Both pairs pass the dataviz palette validator against its respective light/dark surfaces. Chart text stays in native system ink.

No chart hover inspector in this minimal macOS 13 prototype; current totals, native per-app table, and accessible chart values remain available. No telemetry is sent off-device by the UI.
