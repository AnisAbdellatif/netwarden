---
id: android-port
title: Android port
status: active
created: 2026-11-30T19:04:41.066Z
updated: 2026-11-30T19:04:41.066Z
tags: []
---

## Goal
NetWarden on Android (branch `feat/android-implementation`, worktree `../wt/netwarden/android-implementation`), reusing the Rust core. Basic UI first, iterate later.

## Key decisions (see android/PLAN.md)
- Local `VpnService` + Rust user-space stack (`ipstack`) for monitor/block/limit; own app excluded from VPN (no `protect()`).
- Rust `netplatform::android` backend behind `NetBackend`; `crates/netandroid` UniFFI 0.33 facade (`NetCore`) over `netcore::Engine`, Rust tick thread.
- Kotlin: AGP 9.5 built-in Kotlin, Compose BOM 2026.11.01, Navigation 3, compileSdk 37.1, minSdk 29, FGS type `specialUse`.
- `deny_in` not enforceable (LAN inbound bypasses VPN): UI has one Block switch (Dir::Both).
- Implementation delegated to Gemini 3.8 Flash High subagents (user request).

## Status
Phase A (backend, facade, Gradle+service) in progress; then Compose UI; then emulator test (AVD `netwarden37`).
