#if NETWARDEN_SWIFTUI
import AppKit
import SwiftUI

@MainActor
struct NativeApplication: App {
    @NSApplicationDelegateAdaptor(NativeApplicationDelegate.self) private var delegate
    @StateObject private var store: NativeStore
    @State private var confirmUninstall = false
    @State private var showAbout = false

    init() {
        let store = NativeStore()
        _store = StateObject(wrappedValue: store)
        NativeApplicationDelegate.store = store
    }

    var body: some Scene {
        Window("NetWarden", id: "netwarden") {
            NativeRootView(store: store)
                .modifier(NativeContentZoom())
                .frame(minWidth: 850, minHeight: 540)
                .background(NativeWindowSizing())
                .alert("Uninstall NetWarden?", isPresented: $confirmUninstall) {
                    Button("Uninstall", role: .destructive) { store.send("uninstall", [:]) }
                    Button("Cancel", role: .cancel) {}
                } message: {
                    Text("This removes the network extension, proxy and filter settings, saved rules, preferences and usage data. Removal cannot be undone. NetWarden will stop monitoring and must be closed afterward, even if removal fails.")
                }
                .sheet(isPresented: $showAbout) {
                    NativeAboutView(store: store)
                }
        }
        .defaultSize(width: 1180, height: 760)
        .commands {
            CommandGroup(replacing: .appInfo) {
                Button("About NetWarden") { showAbout = true }
            }
            CommandGroup(after: .appSettings) {
                Button("Uninstall NetWarden…") { confirmUninstall = true }
                    .disabled(store.snapshot?.writable != true || !store.controlsEnabled)
            }
        }
        Settings {
            NativePreferencesView(store: store)
                .disabled(!store.controlsEnabled)
        }
    }
}

@MainActor
private final class NativeApplicationDelegate: NSObject, NSApplicationDelegate {
    static weak var store: NativeStore?
    private var terminating = false

    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApplication.shared.setActivationPolicy(.regular)
        NSApplication.shared.activate(ignoringOtherApps: true)
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        guard let store = Self.store else { return .terminateNow }
        guard !terminating else { return .terminateLater }
        terminating = true
        store.close { sender.reply(toApplicationShouldTerminate: true) }
        return .terminateLater
    }
}

private struct NativeRootView: View {
    @ObservedObject var store: NativeStore
    @State private var section: NativeSection? = .activity
    @State private var filterQuery = ""
    @State private var filterTrigger: UUID?
    @State private var rulesFilterQuery = ""
    @State private var rulesFilterTrigger: UUID?
    @State private var rulesAddTrigger: UUID?

    var body: some View {
        NavigationSplitView {
            List(selection: $section) {
                Section("Monitor") {
                    ForEach(NativeSection.monitorSections) { item in
                        sidebarRow(item)
                    }
                }
                Section("Control") {
                    ForEach(NativeSection.controlSections) { item in
                        sidebarRow(item)
                    }
                }
                Section("System") {
                    ForEach(NativeSection.systemSections) { item in
                        sidebarRow(item)
                    }
                }
            }
            .listStyle(.sidebar)
            .navigationTitle("NetWarden")
            .navigationSplitViewColumnWidth(min: 180, ideal: 205, max: 255)
        } detail: {
            ZStack {
                NativeAmbientBackdrop(accent: (section ?? .activity).accentColor)
                VStack(spacing: 0) {
                    if let notice = store.snapshot?.notice {
                        HStack(spacing: 8) {
                            Image(systemName: store.snapshot?.writable == true ? "info.circle.fill" : "eye.fill")
                                .foregroundStyle(store.snapshot?.writable == true ? Color.blue : Color.cyan)
                            Text(notice).font(.caption.weight(.medium)).foregroundStyle(.primary.opacity(0.85))
                            Spacer()
                        }
                        .padding(.horizontal, 12)
                        .padding(.vertical, 6)
                        .nativeGlassCard(tint: (store.snapshot?.writable == true ? Color.blue : Color.cyan).opacity(0.08), cornerRadius: 10)
                        .padding(.horizontal, 14)
                        .padding(.top, 10)
                    }
                    if let healthAlert = healthIssue, section != .status {
                        HStack(spacing: 8) {
                            Image(systemName: "exclamationmark.triangle.fill")
                                .foregroundStyle(.orange)
                            Text(healthAlert).font(.caption.weight(.medium))
                            Spacer()
                            Button("See Status") { section = .status }
                                .controlSize(.small)
                        }
                        .padding(.horizontal, 12)
                        .padding(.vertical, 6)
                        .nativeGlassCard(tint: Color.orange.opacity(0.12), cornerRadius: 10)
                        .padding(.horizontal, 14)
                        .padding(.top, 8)
                    }
                    if let error = store.actionError ?? store.snapshot?.error {
                        HStack(spacing: 8) {
                            Label(error, systemImage: "exclamationmark.triangle.fill")
                                .font(.callout.weight(.medium))
                            Spacer()
                            Button("Dismiss") { store.actionError = nil }
                                .controlSize(.small)
                        }
                        .foregroundStyle(.red)
                        .padding(.horizontal, 12)
                        .padding(.vertical, 8)
                        .nativeGlassCard(tint: Color.red.opacity(0.14), cornerRadius: 10)
                        .padding(.horizontal, 14)
                        .padding(.top, 8)
                    }
                if store.uninstallStarted {
                    VStack(spacing: 16) {
                        if let result = store.uninstallResult {
                            Text(result).textSelection(.enabled)
                            Text("Monitoring has stopped. Close NetWarden before using it again.").foregroundStyle(.secondary)
                        } else {
                            ProgressView("Removing NetWarden…")
                        }
                        Button("Close NetWarden") { NSApplication.shared.terminate(nil) }
                            .disabled(store.uninstallResult == nil)
                    }
                    .padding().frame(maxWidth: .infinity, maxHeight: .infinity)
                } else {
                    if let updater = store.snapshot?.services?.updater {
                        NativeUpdateBanner(updater: updater, writable: store.snapshot?.writable == true, send: store.send)
                    }
                    Group {
                        switch section ?? .activity {
                        case .activity:
                            NativeActivityView(
                                store: store,
                                navigate: { section = $0 },
                                filterQuery: filterQuery,
                                filterTrigger: filterTrigger,
                                onManageRules: { query in
                                    rulesFilterQuery = query
                                    rulesFilterTrigger = UUID()
                                    section = .rules
                                },
                                onAddRule: {
                                    rulesAddTrigger = UUID()
                                    section = .rules
                                }
                            )
                        case .rules:
                            NativeRulesView(
                                store: store,
                                filterQuery: rulesFilterQuery,
                                filterTrigger: rulesFilterTrigger,
                                addTrigger: rulesAddTrigger
                            )
                        case .status: NativeStatusView(store: store)
                        case let section:
                            NativeAuxiliaryView(
                                store: store,
                                section: section,
                                onApplyFilter: { query in
                                    filterQuery = query
                                    filterTrigger = UUID()
                                    self.section = .activity
                                }
                            )
                        }
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .disabled(!store.controlsEnabled)
                }
                }
            }
            .navigationTitle((section ?? .activity).title)
        }
    }

    private var healthIssue: String? {
        guard let snapshot = store.snapshot else { return nil }
        let features = [snapshot.status.monitor, snapshot.status.firewall, snapshot.status.limiter]
        if features.contains(where: { $0.state == "unavailable" }) {
            return "Some network features are unavailable."
        }
        if features.contains(where: { $0.state == "needs_admin" }) {
            return "Limited mode — administrator privileges required."
        }
        if let doctor = snapshot.services?.doctor, doctor.checks.contains(where: { $0.level == "fail" }) {
            return "Network Doctor detected a problem."
        }
        return nil
    }

    private func sidebarRow(_ item: NativeSection) -> some View {
        HStack(spacing: 8) {
            NativeIconBadge(systemImage: item.systemImage, color: item.accentColor, size: 20)
            Text(item.title)
            if item == .status, healthIssue != nil {
                Spacer()
                Circle()
                    .fill(Color.orange)
                    .frame(width: 7, height: 7)
                    .accessibilityLabel("Attention needed")
            }
        }
        .tag(item)
    }
}

struct NativeStatusView: View {
    @ObservedObject var store: NativeStore

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                if let snapshot = store.snapshot {
                    HStack(alignment: .top, spacing: 12) {
                        serviceCard(
                            "Monitor",
                            icon: "waveform.path.ecg",
                            tint: .blue,
                            snapshot.status.monitor,
                            description: "Tracks live per-application download and upload rates, active connections, and persisted usage totals across your Mac."
                        )
                        serviceCard(
                            "Firewall",
                            icon: "hand.raised.fill",
                            tint: .red,
                            snapshot.status.firewall,
                            description: "Enforces per-application Allow and Block rules for incoming connections and internet access through the NetWarden content filter."
                        )
                        serviceCard(
                            "Limiter",
                            icon: "gauge.with.dots.needle.33percent",
                            tint: .orange,
                            snapshot.status.limiter,
                            description: snapshot.status.limiter_hint ?? "Shapes download and upload bandwidth and applies priority caps through the NetWarden transparent proxy while NetWarden is open."
                        )
                    }
                    .fixedSize(horizontal: false, vertical: true)

                    HStack(alignment: .top, spacing: 14) {
                        if let doctor = snapshot.services?.doctor {
                            VStack(alignment: .leading, spacing: 10) {
                                HStack(spacing: 8) {
                                    NativeIconBadge(systemImage: "cross.case.fill", color: .teal, size: 24)
                                    Text("Network Doctor").font(.headline)
                                }
                                Divider()
                                NativeDoctorView(doctor: doctor, writable: snapshot.writable, send: store.send)
                                    .disabled(!store.canRunDoctor)
                            }
                            .padding(14)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .nativeContentCard(cornerRadius: 12)
                        }

                        VStack(alignment: .leading, spacing: 10) {
                            HStack(spacing: 8) {
                                NativeIconBadge(systemImage: "lock.shield.fill", color: .indigo, size: 24)
                                Text("Session").font(.headline)
                            }
                            Divider()
                            statusRow("Access") {
                                NativeStatusBadge(
                                    text: snapshot.writable ? "Write enabled" : "Read-only",
                                    color: snapshot.writable ? .green : .cyan
                                )
                            }
                            statusRow("Host") { Text(snapshot.host).font(.callout.weight(.medium)) }
                            statusRow("Platform") { Text(snapshot.status.platform ?? "macOS").font(.callout).foregroundStyle(.secondary) }
                            statusRow("Blocker switch") {
                                NativeStatusBadge(text: snapshot.blocker_on ? "On" : "Off", color: snapshot.blocker_on ? .green : .secondary)
                            }
                            statusRow("Limiter switch") {
                                NativeStatusBadge(text: snapshot.limiter_on ? "On" : "Off", color: snapshot.limiter_on ? .green : .secondary)
                            }
                            statusRow("Priority switch") {
                                NativeStatusBadge(text: snapshot.priorityOn ? "On" : "Off", color: snapshot.priorityOn ? .green : .secondary)
                            }
                            statusRow("Quota switch") {
                                NativeStatusBadge(text: snapshot.quotaOn ? "On" : "Off", color: snapshot.quotaOn ? .green : .secondary)
                            }
                            Divider()
                            VStack(alignment: .leading, spacing: 4) {
                                HStack {
                                    Text("Config directory").font(.caption).foregroundStyle(.secondary)
                                    Spacer()
                                    Button("Reveal") {
                                        NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: snapshot.config_dir)])
                                    }
                                    .controlSize(.mini)
                                }
                                Text(snapshot.config_dir)
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                                    .lineLimit(2)
                                    .truncationMode(.middle)
                                    .textSelection(.enabled)
                            }
                            if let notice = snapshot.notice {
                                Divider()
                                Text(notice).font(.caption).foregroundStyle(.secondary)
                            }
                            if let error = snapshot.error {
                                Divider()
                                Text(error).font(.caption).foregroundStyle(.red)
                            }
                            if let error = store.actionError {
                                Divider()
                                Text(error).font(.caption).foregroundStyle(.red)
                            }
                        }
                        .padding(14)
                        .frame(minWidth: 270, idealWidth: 320, maxWidth: 360, alignment: .leading)
                        .nativeContentCard(cornerRadius: 12)
                    }
                } else {
                    VStack(spacing: 10) {
                        ProgressView()
                        Text("Connecting to the monitor…").foregroundStyle(.secondary)
                        if let error = store.actionError { Text(error).foregroundStyle(.red) }
                    }
                    .frame(maxWidth: .infinity, minHeight: 240)
                }
            }
            .padding(16)
        }
    }

    private func serviceCard(_ title: String, icon: String, tint: Color, _ feature: NativeFeature, description: String) -> some View {
        let color: Color = feature.state == "active" ? .green : feature.state == "idle" ? .secondary : feature.state == "needs_admin" ? .orange : .red
        return VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 8) {
                NativeIconBadge(systemImage: icon, color: tint, size: 24)
                Text(title).font(.headline)
                Spacer(minLength: 4)
                NativeStatusBadge(text: feature.state.replacingOccurrences(of: "_", with: " ").capitalized, color: color)
            }
            if let reason = feature.reason, !reason.isEmpty {
                Text(reason)
                    .font(.caption)
                    .foregroundStyle(color == .red || color == .orange ? color : .secondary)
                    .fixedSize(horizontal: false, vertical: true)
            }
            Text(description)
                .font(.caption)
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
        }
        .padding(12)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .nativeGlassCard(tint: color.opacity(0.06), cornerRadius: 12)
    }

    private func statusRow<Content: View>(_ label: String, @ViewBuilder content: () -> Content) -> some View {
        HStack {
            Text(label).font(.callout).foregroundStyle(.secondary)
            Spacer()
            content()
        }
    }
}

private struct NativeAboutView: View {
    @ObservedObject var store: NativeStore
    @Environment(\.dismiss) private var dismiss

    private static let repositoryURL = URL(string: "https://github.com/AnisAbdellatif/netwarden")!

    private var version: String {
        (Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String) ?? "dev"
    }

    private var arch: String {
        #if arch(arm64)
        return "arm64"
        #elseif arch(x86_64)
        return "x86_64"
        #else
        return "unknown"
        #endif
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("NetWarden").font(.title.weight(.semibold))
            VStack(alignment: .leading, spacing: 4) {
                Text("Version").font(.headline)
                Divider()
                Text(version).textSelection(.enabled)
                Text("\(store.snapshot?.status.platform ?? "macOS") (\(arch))")
                    .foregroundStyle(.secondary)
            }
            VStack(alignment: .leading, spacing: 6) {
                Text("Status").font(.headline)
                Divider()
                if let status = store.snapshot?.status {
                    statusRow("Usage tracking", status.monitor)
                    statusRow("Blocking", status.firewall)
                    statusRow("Speed limits", status.limiter)
                } else {
                    Text("Waiting for monitor status…").foregroundStyle(.secondary)
                }
            }
            HStack {
                Link("NetWarden website", destination: Self.repositoryURL)
                Spacer()
                Button("OK") { dismiss() }.keyboardShortcut(.defaultAction)
            }
            .padding(.top, 4)
        }
        .padding(24)
        .frame(width: 400)
    }

    private func statusRow(_ name: String, _ feature: NativeFeature) -> some View {
        HStack(alignment: .top, spacing: 8) {
            Circle()
                .fill(statusColor(feature.state))
                .frame(width: 8, height: 8)
                .padding(.top, 5)
            VStack(alignment: .leading, spacing: 2) {
                Text("\(name): \(statusLabel(feature))")
                if let reason = feature.reason, !reason.isEmpty {
                    Text(reason).font(.caption).foregroundStyle(.secondary)
                }
            }
        }
    }

    private func statusLabel(_ feature: NativeFeature) -> String {
        switch feature.state {
        case "active": return "Active"
        case "idle": return "Idle"
        case "needs_admin": return "Needs administrator"
        case "unavailable": return "Unavailable"
        default: return feature.state.replacingOccurrences(of: "_", with: " ")
        }
    }

    private func statusColor(_ state: String) -> Color {
        switch state {
        case "active": return .green
        case "idle": return .secondary
        case "needs_admin": return .orange
        default: return .red
        }
    }
}

// Native frame autosaving is independent of egui's layout preferences.
private struct NativeWindowSizing: NSViewRepresentable {
    final class WindowView: NSView {
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            guard let window, window.frameAutosaveName.isEmpty else { return }
            window.setFrameAutosaveName("NetWardenNativeWindow")
            window.setFrameUsingName("NetWardenNativeWindow")
        }
    }
    func makeNSView(context: Context) -> NSView { WindowView() }
    func updateNSView(_ nsView: NSView, context: Context) {}
}
#endif
