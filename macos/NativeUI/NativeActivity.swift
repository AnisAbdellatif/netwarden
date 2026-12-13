import SwiftUI
import Charts
import AppKit

func nativeTrafficText(_ value: Double, bits: Bool, rate: Bool = false) -> String {
    guard value.isFinite, value >= 0 else { return "—" }
    let units = bits ? ["b", "Kb", "Mb", "Gb", "Tb", "Pb", "Eb"] : ["B", "KB", "MB", "GB", "TB", "PB", "EB"]
    var scaled = value * (bits ? 8 : 1)
    var index = 0
    while scaled >= 1024, index < units.count - 1 { scaled /= 1024; index += 1 }
    return scaled.formatted(.number.precision(.fractionLength(index == 0 ? 0 : 1))) + " " + units[index] + (rate ? "/s" : "")
}

struct NativeActivityView: View {
    @ObservedObject var store: NativeStore
    var navigate: ((NativeSection) -> Void)? = nil
    var filterQuery = ""
    var filterTrigger: UUID? = nil
    var onManageRules: ((String) -> Void)? = nil
    var onAddRule: (() -> Void)? = nil
    @ObservedObject private var preferences = NativePreferences.shared
    @State private var search = ""
    @State private var visibility = "All"
    @State private var sort = [KeyPathComparator(\NativeAppRow.onlineRank, order: .reverse)]
    @State private var confirmation: ActivityConfirmation?
    @State private var limitEditor: ActivityLimitTarget?
    @State private var showInspector = true

    private var bits: Bool { preferences.values.bits }
    private var selected: NativeAppRow? { store.snapshot?.apps.first { $0.key == store.selectedKey } }

    private func computeApps() -> ([NativeAppRow], Set<String>) {
        var comparators = sort
        if let first = comparators.first, first.keyPath == \NativeAppRow.onlineRank {
            comparators.insert(KeyPathComparator(\NativeAppRow.totalRate, order: first.order), at: 1)
        }
        comparators.append(KeyPathComparator(\NativeAppRow.name))
        comparators.append(KeyPathComparator(\NativeAppRow.key))
        let rows = (store.snapshot?.apps ?? []).filter {
            (visibility == "All" || (visibility == "Online" ? $0.active : !$0.active)) &&
            (search.isEmpty || $0.name.localizedCaseInsensitiveContains(search) || $0.path.localizedCaseInsensitiveContains(search))
        }.sorted(using: comparators)
        var counts: [String: Int] = Dictionary(minimumCapacity: rows.count)
        var duplicates = Set<String>()
        for app in rows {
            let next = (counts[app.name] ?? 0) + 1
            counts[app.name] = next
            if next == 2 { duplicates.insert(app.name) }
        }
        return (rows, duplicates)
    }

    var body: some View {
        Group {
            if let snapshot = store.snapshot {
                HSplitView {
                    VStack(alignment: .leading, spacing: 12) {
                        if let error = preferences.error {
                            Label(error, systemImage: "exclamationmark.triangle.fill")
                                .font(.callout)
                                .foregroundStyle(.orange)
                        }
                        summaryStrip(snapshot)
                        if preferences.values.with_chart {
                            NativeActivityTimeline(
                                history: snapshot.history,
                                selection: store.selectedKey,
                                name: selected?.name ?? snapshot.host,
                                preferences: preferences,
                                writable: snapshot.writable
                            )
                        }
                        appTable
                    }
                    .padding(14)
                    .frame(minWidth: 480, maxWidth: .infinity, maxHeight: .infinity)

                    if showInspector {
                        ScrollView {
                            inspector(snapshot)
                                .padding(14)
                        }
                        .background(.ultraThinMaterial)
                        .frame(minWidth: 280, idealWidth: 325, maxWidth: 420)
                    }
                }
            } else {
                VStack(spacing: 10) {
                    ProgressView()
                    Text("Waiting for the monitor’s first snapshot…")
                        .foregroundStyle(.secondary)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .searchable(text: $search, placement: .toolbar, prompt: "Search apps or paths")
        .toolbar {
            ToolbarItem(placement: .principal) {
                Picker("Show", selection: $visibility) {
                    ForEach(["All", "Online", "Offline"], id: \.self) { Text($0).tag($0) }
                }
                .pickerStyle(.segmented)
                .frame(width: 210)
                .help("Filter applications by network activity")
            }
            ToolbarItemGroup(placement: .primaryAction) {
                Menu {
                    Button("Status, online first") { sort = [KeyPathComparator(\NativeAppRow.onlineRank, order: .reverse)] }
                    Button("Status, offline first") { sort = [KeyPathComparator(\NativeAppRow.onlineRank, order: .forward)] }
                    Button("Rule status, most rules first") { sort = [KeyPathComparator(\NativeAppRow.ruleStatusCount, order: .reverse)] }
                    Divider()
                    Button("Name, ascending") { sort = [KeyPathComparator(\NativeAppRow.name)] }
                    Button("Path, ascending") { sort = [KeyPathComparator(\NativeAppRow.path)] }
                    Button("Path, descending") { sort = [KeyPathComparator(\NativeAppRow.path, order: .reverse)] }
                } label: {
                    Label("Sort", systemImage: "arrow.up.arrow.down")
                }
                .help("Sort applications")

                Button {
                    navigate?(.filters)
                } label: {
                    Label("Filters", systemImage: "line.3.horizontal.decrease.circle")
                }
                .disabled(navigate == nil)
                .help("Open saved filters")

                if #available(macOS 14.0, *) {
                    SettingsLink {
                        Label("Settings", systemImage: "gearshape")
                    }
                    .help("Open NetWarden Settings (⌘,)")
                } else {
                    Button {
                        NSApp.sendAction(Selector(("showPreferencesWindow:")), to: nil, from: nil)
                    } label: {
                        Label("Settings", systemImage: "gearshape")
                    }
                    .help("Open NetWarden Settings (⌘,)")
                }

                Menu {
                    if let snapshot = store.snapshot {
                        Toggle("Blocker Enabled", isOn: Binding(
                            get: { snapshot.blocker_on },
                            set: { store.send("set_switch", ["which": "blocker", "on": $0]) }
                        ))
                        .disabled(!snapshot.writable)
                        Toggle("Limiter Enabled", isOn: Binding(
                            get: { snapshot.limiter_on },
                            set: { store.send("set_switch", ["which": "limiter", "on": $0]) }
                        ))
                        .disabled(!snapshot.writable)
                        Toggle("Priority Enabled", isOn: Binding(
                            get: { snapshot.priorityOn },
                            set: { store.send("set_switch", ["which": "priority", "on": $0]) }
                        ))
                        .disabled(!snapshot.writable)
                        Toggle("Quota Enabled", isOn: Binding(
                            get: { snapshot.quotaOn },
                            set: { store.send("set_switch", ["which": "quota", "on": $0]) }
                        ))
                        .disabled(!snapshot.writable)
                        Divider()
                    }
                    Button("Reset all traffic totals…", role: .destructive) {
                        confirmation = .init(
                            action: "reset_totals",
                            key: nil,
                            title: "Reset all traffic totals?",
                            detail: "This clears saved traffic totals for every application. It cannot be undone."
                        )
                    }
                    .disabled(store.snapshot?.writable != true)
                } label: {
                    Label("More Actions", systemImage: "ellipsis.circle")
                }
                .help("Policy switches and Activity actions")

                Button {
                    withAnimation(.easeInOut(duration: 0.15)) { showInspector.toggle() }
                } label: {
                    Label("Inspector", systemImage: "sidebar.right")
                }
                .keyboardShortcut("i", modifiers: [.command, .option])
                .help(showInspector ? "Hide Inspector (⌥⌘I)" : "Show Inspector (⌥⌘I)")
            }
        }
        .onAppear {
            loadPreferences()
            if filterTrigger != nil { applyFilter() }
        }
        .onChange(of: store.snapshot?.config_dir) { _ in loadPreferences() }
        .onChange(of: filterTrigger) { _ in applyFilter() }
        .sheet(item: $limitEditor) { target in NativeActivityLimitEditor(store: store, target: target) }
        .alert(item: $confirmation) { target in
            Alert(
                title: Text(target.title),
                message: Text(target.detail),
                primaryButton: .destructive(Text(target.action == "delete_rules" ? "Delete rules" : "Reset totals")) {
                    store.send(target.action, target.key.map { ["key": $0] } ?? [:])
                },
                secondaryButton: .cancel()
            )
        }
    }

    private var appTable: some View {
        let (rows, duplicates) = computeApps()
        return Group {
            // macOS 13 cannot conditionally include individual TableColumns.
            if preferences.values.more_columns {
                Table(rows, selection: $store.selectedKey, sortOrder: $sort) {
                    TableColumn("Application", value: \.name) { app in appCell(app, duplicate: duplicates.contains(app.name)) }.width(min: 180, ideal: 230)
                    TableColumn("Status", value: \.onlineRank, content: statusCell).width(min: 62, ideal: 70)
                    TableColumn("Rule status", value: \.ruleStatusCount, content: ruleStatusCell).width(min: 80, ideal: 110)
                    TableColumn("Download", value: \.down) { app in rate(app.down, tint: NativeTheme.download) }.width(min: 88, ideal: 100)
                    TableColumn("Upload", value: \.up) { app in rate(app.up, tint: NativeTheme.upload) }.width(min: 88, ideal: 100)
                    TableColumn("Received", value: \.total_in) { app in numeric(nativeTrafficText(Double(app.total_in), bits: bits)) }.width(min: 82, ideal: 92)
                    TableColumn("Sent", value: \.total_out) { app in numeric(nativeTrafficText(Double(app.total_out), bits: bits)) }.width(min: 82, ideal: 92)
                    TableColumn("Connections", value: \.connections) { app in numeric(app.connections.formatted()) }.width(min: 78, ideal: 86)
                }
                .contextMenu(forSelectionType: NativeAppRow.ID.self) { selection in
                    if let key = selection.first, let app = store.snapshot?.apps.first(where: { $0.key == key }) {
                        rowContextMenu(app)
                    }
                }
            } else {
                Table(rows, selection: $store.selectedKey, sortOrder: $sort) {
                    TableColumn("Application", value: \.name) { app in appCell(app, duplicate: duplicates.contains(app.name)) }.width(min: 190, ideal: 250)
                    TableColumn("Status", value: \.onlineRank, content: statusCell).width(min: 64, ideal: 72)
                    TableColumn("Rule status", value: \.ruleStatusCount, content: ruleStatusCell).width(min: 84, ideal: 115)
                    TableColumn("Download", value: \.down) { app in rate(app.down, tint: NativeTheme.download) }.width(min: 95, ideal: 110)
                    TableColumn("Upload", value: \.up) { app in rate(app.up, tint: NativeTheme.upload) }.width(min: 95, ideal: 110)
                }
                .contextMenu(forSelectionType: NativeAppRow.ID.self) { selection in
                    if let key = selection.first, let app = store.snapshot?.apps.first(where: { $0.key == key }) {
                        rowContextMenu(app)
                    }
                }
            }
        }
        .nativeTableChrome()
        .frame(minHeight: 190)
        .overlay {
            if rows.isEmpty {
                VStack(spacing: 6) {
                    Image(systemName: search.isEmpty ? "network.slash" : "magnifyingglass")
                        .font(.title2)
                        .foregroundStyle(.secondary)
                    Text(search.isEmpty ? "No applications in this view" : "No matching application names or paths")
                        .foregroundStyle(.secondary)
                }
                .padding()
            }
        }
    }

    @ViewBuilder
    private func rowContextMenu(_ app: NativeAppRow) -> some View {
        let writable = store.snapshot?.writable == true
        Group {
            Menu("Incoming Connections") {
                Button("Allow") { store.send("set_fw", ["key": app.key, "dir": "In", "decision": "Allow"]) }
                Button("Block") { store.send("set_fw", ["key": app.key, "dir": "In", "decision": "Deny"]) }
                Button("Not set") { store.send("set_fw", ["key": app.key, "dir": "In", "decision": NSNull()]) }
            }
            Menu("Internet Access") {
                Button("Allow") { store.send("set_fw", ["key": app.key, "dir": "Out", "decision": "Allow"]) }
                Button("Block") { store.send("set_fw", ["key": app.key, "dir": "Out", "decision": "Deny"]) }
                Button("Not set") { store.send("set_fw", ["key": app.key, "dir": "Out", "decision": NSNull()]) }
            }
            Button("Set Download Limit…") {
                limitEditor = .init(key: app.key, name: app.name, direction: .in, value: app.limit_in)
            }
            Button("Set Upload Limit…") {
                limitEditor = .init(key: app.key, name: app.name, direction: .out, value: app.limit_out)
            }
            Menu("Priority") {
                Button("Not set") { store.send("set_priority", ["key": app.key, "level": NSNull()]) }
                ForEach(NativePriority.allCases, id: \.rawValue) { level in
                    Button(level.rawValue) { store.send("set_priority", ["key": app.key, "level": level.rawValue]) }
                }
            }
        }
        .disabled(!writable)
        Divider()
        if let onManageRules {
            Button("Manage Rules") {
                store.selectedKey = app.key
                onManageRules(app.name)
            }
        }
        if let onAddRule {
            Button("Add Rule…") {
                store.selectedKey = app.key
                onAddRule()
            }
            .disabled(!writable)
        }
        Button("Reset App Totals…", role: .destructive) {
            confirmation = .init(
                action: "reset_totals",
                key: app.key,
                title: "Reset totals for \(app.name)?",
                detail: "Saved received and sent totals will be cleared. This cannot be undone."
            )
        }
        .disabled(!writable)
        Divider()
        Button("Show in Finder") {
            NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: app.path)])
        }
        Button("Copy Path") {
            NSPasteboard.general.clearContents()
            NSPasteboard.general.setString(app.path, forType: .string)
        }
    }

    private func appCell(_ app: NativeAppRow, duplicate: Bool) -> some View {
        HStack(spacing: 8) {
            Image(nsImage: NativeAppIconCache.icon(for: app.path))
                .resizable()
                .interpolation(.high)
                .frame(width: 18, height: 18)
                .accessibilityHidden(true)
            Text(app.name)
                .lineLimit(1)
                .truncationMode(.tail)
            if duplicate {
                Text(URL(fileURLWithPath: app.path).deletingLastPathComponent().path)
                    .font(.caption)
                    .foregroundStyle(.tertiary)
                    .lineLimit(1)
                    .truncationMode(.head)
            }
        }
        .help(app.path)
    }

    private func statusCell(_ app: NativeAppRow) -> some View {
        HStack(spacing: 5) {
            Circle()
                .fill(app.active ? Color.green : Color.secondary.opacity(0.45))
                .frame(width: 7, height: 7)
            Text(app.active ? "Online" : "Offline")
                .font(.caption)
                .foregroundStyle(app.active ? .primary : .secondary)
        }
    }

    private func ruleStatusCell(_ app: NativeAppRow) -> some View {
        let summary = ruleStatusSummary(app)
        return Group {
            if summary == "—" {
                Text("—").foregroundStyle(.tertiary)
            } else {
                Text(summary)
                    .font(.caption.weight(.medium))
                    .lineLimit(1)
                    .padding(.horizontal, 7)
                    .padding(.vertical, 2)
                    .background(ruleBadgeColor(app).opacity(0.16), in: Capsule())
                    .foregroundStyle(ruleBadgeColor(app))
            }
        }
    }

    private func ruleBadgeColor(_ app: NativeAppRow) -> Color {
        if app.firewall_in == "Deny" || app.firewall_out == "Deny" { return .red }
        if app.limit_in != nil || app.limit_out != nil { return .blue }
        if app.priority != nil { return .purple }
        return .secondary
    }

    private func ruleStatusSummary(_ app: NativeAppRow) -> String {
        var parts: [String] = []
        if let fwIn = app.firewall_in, let fwOut = app.firewall_out, fwIn == fwOut {
            parts.append(fwIn == "Deny" ? "Block" : "Allow")
        } else {
            if let fwIn = app.firewall_in { parts.append(fwIn == "Deny" ? "Block ↓" : "Allow ↓") }
            if let fwOut = app.firewall_out { parts.append(fwOut == "Deny" ? "Block ↑" : "Allow ↑") }
        }
        if app.limit_in != nil && app.limit_out != nil {
            parts.append("Limit ↓↑")
        } else if app.limit_in != nil {
            parts.append("Limit ↓")
        } else if app.limit_out != nil {
            parts.append("Limit ↑")
        }
        if let priority = app.priority { parts.append(priority) }
        if parts.isEmpty {
            return app.ruleStatusCount > 0 ? "\(app.ruleStatusCount) enabled" : "—"
        }
        return parts.joined(separator: " · ")
    }

    private func summaryStrip(_ snapshot: NativeSnapshot) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 10) {
                summaryCard(
                    title: snapshot.host,
                    subtitle: "Computer",
                    icon: "desktopcomputer",
                    accent: .blue,
                    down: snapshot.total_down,
                    up: snapshot.total_up,
                    measured: snapshot.totals_measured,
                    highlighted: store.selectedKey == nil,
                    action: { store.selectedKey = nil }
                )
                summaryCard(
                    title: "Internet",
                    subtitle: "External",
                    icon: "globe",
                    accent: .teal,
                    down: snapshot.internet_down,
                    up: snapshot.internet_up,
                    measured: snapshot.totals_measured,
                    highlighted: false,
                    action: nil
                )
                summaryCard(
                    title: "Local Network",
                    subtitle: "LAN",
                    icon: "network",
                    accent: .indigo,
                    down: snapshot.local_down,
                    up: snapshot.local_up,
                    measured: snapshot.totals_measured,
                    highlighted: false,
                    action: nil
                )
            }
            if !snapshot.totals_measured {
                Text("Computer-wide rates are unavailable; per-app rates may still be reported.")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
        }
    }

    @ViewBuilder
    private func summaryCard(
        title: String,
        subtitle: String,
        icon: String,
        accent: Color,
        down: Double,
        up: Double,
        measured: Bool,
        highlighted: Bool,
        action: (() -> Void)?
    ) -> some View {
        let card = VStack(alignment: .leading, spacing: 9) {
            HStack(spacing: 7) {
                NativeIconBadge(systemImage: icon, color: accent, size: 22)
                Text(title)
                    .font(.subheadline.weight(.semibold))
                    .lineLimit(1)
                Spacer(minLength: 4)
                Text(subtitle)
                    .font(.caption2.weight(.medium))
                    .foregroundStyle(accent.opacity(0.9))
                    .padding(.horizontal, 6)
                    .padding(.vertical, 2)
                    .background(accent.opacity(0.14), in: Capsule())
            }
            HStack(spacing: 12) {
                HStack(spacing: 4) {
                    Image(systemName: "arrow.down.circle.fill")
                        .font(.caption)
                        .foregroundStyle(NativeTheme.download)
                    Text(measured ? nativeTrafficText(down, bits: bits, rate: true) : "—")
                        .font(.callout.weight(.semibold))
                        .monospacedDigit()
                        .lineLimit(1)
                }
                Spacer(minLength: 4)
                HStack(spacing: 4) {
                    Image(systemName: "arrow.up.circle.fill")
                        .font(.caption)
                        .foregroundStyle(NativeTheme.upload)
                    Text(measured ? nativeTrafficText(up, bits: bits, rate: true) : "—")
                        .font(.callout.weight(.semibold))
                        .monospacedDigit()
                        .lineLimit(1)
                }
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 10)
        .frame(maxWidth: .infinity, alignment: .leading)

        if let action {
            Button(action: action) {
                card
                    .nativeGlassCard(
                        tint: highlighted ? accent.opacity(0.16) : accent.opacity(0.05),
                        cornerRadius: 12,
                        interactive: true
                    )
                    .overlay {
                        if highlighted {
                            RoundedRectangle(cornerRadius: 12, style: .continuous)
                                .strokeBorder(accent.opacity(0.55), lineWidth: 1.25)
                                .allowsHitTesting(false)
                        }
                    }
            }
            .buttonStyle(.plain)
            .help("Inspect whole-computer traffic and history")
        } else {
            card
                .nativeContentCard(cornerRadius: 12)
        }
    }

    @ViewBuilder private func inspector(_ snapshot: NativeSnapshot) -> some View {
        VStack(alignment: .leading, spacing: 14) {
            if let app = selected {
                HStack(alignment: .center, spacing: 10) {
                    Image(nsImage: NativeAppIconCache.icon(for: app.path))
                        .resizable()
                        .interpolation(.high)
                        .frame(width: 32, height: 32)
                        .accessibilityHidden(true)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(app.name)
                            .font(.headline)
                            .lineLimit(1)
                        HStack(spacing: 5) {
                            Circle()
                                .fill(app.active ? Color.green : Color.secondary.opacity(0.5))
                                .frame(width: 6, height: 6)
                            Text(app.active ? "Online" : app.running ? "Running, idle" : "Offline")
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                    }
                    Spacer()
                    Button {
                        NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: app.path)])
                    } label: {
                        Image(systemName: "folder")
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.small)
                    .help("Show in Finder")
                }

                Text(app.path)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(2)
                    .truncationMode(.middle)
                    .textSelection(.enabled)

                VStack(alignment: .leading, spacing: 8) {
                    Text("Traffic").font(.subheadline.weight(.semibold))
                    inspectorRow("Download", nativeTrafficText(app.down, bits: bits, rate: true), valueColor: app.down >= 0.5 ? NativeTheme.download : .secondary)
                    inspectorRow("Upload", nativeTrafficText(app.up, bits: bits, rate: true), valueColor: app.up >= 0.5 ? NativeTheme.upload : .secondary)
                    Divider()
                    inspectorRow("Received", nativeTrafficText(Double(app.total_in), bits: bits))
                    inspectorRow("Sent", nativeTrafficText(Double(app.total_out), bits: bits))
                    inspectorRow("Connections", app.connections.formatted())
                }
                .padding(12)
                .nativeContentCard(cornerRadius: 10)

                appActions(app, snapshot: snapshot)

                Button("Reset this app’s totals") {
                    confirmation = .init(
                        action: "reset_totals",
                        key: app.key,
                        title: "Reset totals for \(app.name)?",
                        detail: "Saved received and sent totals will be cleared. This cannot be undone."
                    )
                }
                .controlSize(.small)
                .disabled(!snapshot.writable)

                VStack(alignment: .leading, spacing: 8) {
                    Text("Connections (\(snapshot.connections.count))").font(.subheadline.weight(.semibold))
                    if snapshot.connections.isEmpty {
                        Text("No connections reported for this application.")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    } else {
                        VStack(alignment: .leading, spacing: 8) {
                            ForEach(Array(snapshot.connections.enumerated()), id: \.offset) { index, connection in
                                if index > 0 { Divider() }
                                VStack(alignment: .leading, spacing: 2) {
                                    HStack {
                                        let protoColor: Color = connection.proto.uppercased() == "TCP" ? .blue : .purple
                                        Text(connection.proto)
                                            .font(.caption2.weight(.semibold))
                                            .padding(.horizontal, 6)
                                            .padding(.vertical, 2)
                                            .background(protoColor.opacity(0.18), in: Capsule())
                                            .foregroundStyle(protoColor)
                                        Text("PID \(connection.pid)")
                                            .font(.caption)
                                            .foregroundStyle(.secondary)
                                        Spacer()
                                        Text(connection.state)
                                            .font(.caption)
                                            .foregroundStyle(.secondary)
                                    }
                                    HStack {
                                        Text("\(connection.local) → \(connection.remote ?? "Listening")")
                                            .font(.caption)
                                            .monospacedDigit()
                                            .foregroundStyle(.secondary)
                                            .textSelection(.enabled)
                                        Spacer(minLength: 4)
                                        Button {
                                            NSPasteboard.general.clearContents()
                                            NSPasteboard.general.setString(connection.remote ?? connection.local, forType: .string)
                                        } label: {
                                            Image(systemName: "doc.on.doc")
                                                .font(.caption2)
                                        }
                                        .buttonStyle(.plain)
                                        .foregroundStyle(.secondary)
                                        .help("Copy address")
                                    }
                                }
                            }
                        }
                    }
                }
                .padding(12)
                .nativeContentCard(cornerRadius: 10)
            } else if store.selectedKey != nil {
                Text("This application is no longer in the snapshot. Select another app or the computer.")
                    .font(.callout)
                    .foregroundStyle(.secondary)
            } else {
                HStack(spacing: 10) {
                    NativeIconBadge(systemImage: "desktopcomputer", color: .blue, size: 32)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(snapshot.host).font(.headline)
                        Text("Whole-computer overview").font(.caption).foregroundStyle(.secondary)
                    }
                }

                VStack(alignment: .leading, spacing: 8) {
                    Text("Totals").font(.subheadline.weight(.semibold))
                    inspectorRow("Saved received", nativeTrafficText(snapshot.apps.reduce(0) { $0 + Double($1.total_in) }, bits: bits), valueColor: NativeTheme.download)
                    inspectorRow("Saved sent", nativeTrafficText(snapshot.apps.reduce(0) { $0 + Double($1.total_out) }, bits: bits), valueColor: NativeTheme.upload)
                    Divider()
                    inspectorRow("Session received", nativeTrafficText(Double(snapshot.session_in), bits: bits), valueColor: NativeTheme.download)
                    inspectorRow("Session sent", nativeTrafficText(Double(snapshot.session_out), bits: bits), valueColor: NativeTheme.upload)
                }
                .padding(12)
                .nativeContentCard(cornerRadius: 10)

                Text("Saved totals sum known applications. Session traffic comes from the computer monitor.")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                Text("Select an application in the table to inspect its rules and live connections.")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func inspectorRow(_ label: String, _ value: String, valueColor: Color = .primary) -> some View {
        HStack {
            Text(label).font(.callout).foregroundStyle(.secondary)
            Spacer()
            Text(value).font(.callout.weight(.medium)).foregroundStyle(valueColor).monospacedDigit().textSelection(.enabled)
        }
    }

    private func appActions(_ app: NativeAppRow, snapshot: NativeSnapshot) -> some View {
        VStack(alignment: .leading, spacing: 10) {
                HStack {
                    Text("Rules").font(.subheadline.weight(.semibold))
                    Spacer()
                    if let onAddRule {
                        Button("Add…") { onAddRule() }
                            .controlSize(.small)
                            .disabled(!snapshot.writable)
                    }
                    Button("Manage") {
                        if let onManageRules {
                            onManageRules(app.name)
                        } else {
                            navigate?(.rules)
                        }
                    }
                    .controlSize(.small)
                    .disabled(onManageRules == nil && navigate == nil)
                }
                Group {
                    HStack {
                        Text("Priority").font(.callout).foregroundStyle(.secondary)
                        Spacer()
                        Menu(app.priority ?? "Not set") {
                            Button("Not set") { store.send("set_priority", ["key": app.key, "level": NSNull()]) }
                            ForEach(NativePriority.allCases, id: \.rawValue) { level in
                                Button(level.rawValue) { store.send("set_priority", ["key": app.key, "level": level.rawValue]) }
                            }
                        }
                        .controlSize(.small)
                        .fixedSize()
                    }
                    ForEach([NativeDir.in, .out], id: \.rawValue) { direction in
                        let incoming = direction == .in
                        let configured = incoming ? app.limit_in : app.limit_out
                        let cap = incoming ? app.cap_in : app.cap_out
                        let firewall = incoming ? app.firewall_in : app.firewall_out
                        Divider()
                        VStack(alignment: .leading, spacing: 6) {
                            Text(incoming ? "Download / Incoming" : "Upload / Internet")
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(.secondary)
                            HStack {
                                Menu("\(incoming ? "Incoming" : "Internet"): \(firewall ?? "Not set")\(snapshot.blocker_on ? "" : " (off)")") {
                                    Button("Not set") { store.send("set_fw", ["key": app.key, "dir": direction.rawValue, "decision": NSNull()]) }
                                    ForEach(NativeFwAction.allCases, id: \.rawValue) { decision in
                                        Button(decision == .deny ? "Block" : "Allow") { store.send("set_fw", ["key": app.key, "dir": direction.rawValue, "decision": decision.rawValue]) }
                                    }
                                }
                                .controlSize(.small)
                                Button(configured.map { "\(incoming ? "Download" : "Upload") limit: \(nativeTrafficText(Double($0), bits: bits, rate: true))" } ?? "Set \(incoming ? "download" : "upload") limit…") {
                                    limitEditor = .init(key: app.key, name: app.name, direction: direction, value: configured)
                                }
                                .controlSize(.small)
                            }
                            if configured != nil {
                                Button("Disable configured limit") {
                                    store.send("set_limit", ["key": app.key, "dir": direction.rawValue, "bytes_per_sec": NSNull()])
                                }
                                .controlSize(.small)
                            }
                            if let cap {
                                Text("Effective cap: \(nativeTrafficText(Double(cap), bits: bits, rate: true))")
                                    .font(.caption2).foregroundStyle(.secondary)
                            }
                            if !snapshot.limiter_on && configured != nil {
                                Text("Limiter is off; configured limits are inactive.")
                                    .font(.caption2).foregroundStyle(.secondary)
                            }
                        }
                    }
                    Divider()
                    Button("Delete this app’s rules", role: .destructive) {
                        confirmation = .init(
                            action: "delete_rules",
                            key: app.key,
                            title: "Delete rules for \(app.name)?",
                            detail: "All configured rules for this app will be removed. This cannot be undone."
                        )
                    }
                    .controlSize(.small)
                }
                .disabled(!snapshot.writable)
            }
            .padding(12)
            .nativeContentCard(cornerRadius: 10)
    }

    private func rate(_ value: Double, tint: Color) -> some View {
        let active = value >= 0.5
        return Text(active ? nativeTrafficText(value, bits: bits, rate: true) : "—")
            .monospacedDigit()
            .foregroundStyle(active ? tint : .secondary.opacity(0.45))
            .frame(maxWidth: .infinity, alignment: .trailing)
    }

    private func numeric(_ text: String) -> some View {
        Text(text).monospacedDigit().frame(maxWidth: .infinity, alignment: .trailing)
    }

    private func loadPreferences() { if let directory = store.snapshot?.config_dir { preferences.load(directory: directory) } }
    private func applyFilter() { search = filterQuery; visibility = "All" }
}

private struct ActivityConfirmation: Identifiable {
    let id = UUID()
    let action: String
    let key: String?
    let title: String
    let detail: String
}

private struct ActivityLimitTarget: Identifiable {
    let id = UUID()
    let key: String
    let name: String
    let direction: NativeDir
    let value: UInt32?
}

private struct NativeActivityLimitEditor: View {
    @ObservedObject var store: NativeStore
    let target: ActivityLimitTarget
    @ObservedObject private var preferences = NativePreferences.shared
    @Environment(\.dismiss) private var dismiss
    @State private var input = ""
    @State private var unit: NativeRateUnit = .KB
    private var value: UInt32? { nativeParseLimit(input, unit: unit) }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("\(target.direction == .in ? "Download" : "Upload") limit for \(target.name)").font(.headline)
            NativeRateField(text: $input, unit: $unit, bits: preferences.values.bits)
            HStack {
                Button("Cancel", role: .cancel) { dismiss() }.keyboardShortcut(.cancelAction)
                Spacer()
                Button("Save limit") {
                    guard let value else { return }
                    store.send("set_limit", ["key": target.key, "dir": target.direction.rawValue, "bytes_per_sec": value])
                    dismiss()
                }.disabled(value == nil || store.snapshot?.writable != true).keyboardShortcut(.defaultAction)
            }
        }.padding(24).frame(width: 440)
            .onAppear {
                if let existing = target.value {
                    let initial = nativeInitialRate(existing, bits: preferences.values.bits)
                    input = initial.text
                    unit = initial.unit
                } else {
                    input = ""
                    unit = preferences.values.bits ? .Kb : .KB
                }
            }
    }
}

private struct NativeHistoryPoint: Identifiable {
    let index: Int
    let secondsAgo: Int
    let down: Double?
    let up: Double?
    let downSegment: Int
    let upSegment: Int
    var id: Int { index }
}

private struct NativeActivityTimeline: View {
    let history: [[Double]]
    let selection: String?
    let name: String
    @ObservedObject var preferences: NativePreferences
    let writable: Bool
    @Environment(\.colorScheme) private var colorScheme
    @State private var paused: [[Double]]?
    @State private var hoverInspect: Int?
    @State private var pinnedInspect: Int?
    @State private var showData = false

    private var settings: NativePreferenceValues { preferences.values }
    private var downColor: Color { NativeTheme.download }
    private var upColor: Color { NativeTheme.upload }
    private var activeInspect: Int? { hoverInspect ?? pinnedInspect }
    private func buildPoints() -> [NativeHistoryPoint] {
        let values = Array((paused ?? history).suffix(settings.chart_buckets))
        var downSegment = 0
        var upSegment = 0
        var result: [NativeHistoryPoint] = []
        result.reserveCapacity(values.count)
        for (index, pair) in values.enumerated() {
            let down: Double? = (pair.indices.contains(0) && pair[0].isFinite && pair[0] >= 0) ? pair[0] : nil
            let up: Double? = (pair.indices.contains(1) && pair[1].isFinite && pair[1] >= 0) ? pair[1] : nil
            if down == nil { downSegment += 1 }
            if up == nil { upSegment += 1 }
            result.append(NativeHistoryPoint(index: index, secondsAgo: (index - values.count + 1) * 2, down: down, up: up, downSegment: downSegment, upSegment: upSegment))
        }
        return result
    }
    private var download: Bool { settings.chart_stream != "Upload" }
    private var upload: Bool { settings.chart_stream != "Download" }
    private var shared: Bool { settings.chart_shared_axis && download && upload }

    var body: some View {
        let points = buildPoints()
        let extent = max(1, points.reduce(0.0) { max($0, $1.down ?? 0, $1.up ?? 0) })
        let activePoint: NativeHistoryPoint? = points.isEmpty ? nil : (activeInspect.map { points[min($0, points.count - 1)] } ?? points.last)
        return VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 10) {
                Label("\(name) Traffic\(paused == nil ? "" : " (Paused)")", systemImage: "chart.xyaxis.line")
                    .font(.subheadline.weight(.semibold))
                    .lineLimit(1)
                Spacer()
                if let point = activePoint {
                    HStack(spacing: 8) {
                        if activeInspect != nil {
                            Text("\(-point.secondsAgo)s ago")
                                .foregroundStyle(.secondary)
                        }
                        if download {
                            legend("↓ \(point.down.map { nativeTrafficText($0, bits: settings.bits, rate: true) } ?? "—")", color: downColor)
                        }
                        if upload {
                            legend("↑ \(point.up.map { nativeTrafficText($0, bits: settings.bits, rate: true) } ?? "—")", color: upColor)
                        }
                    }
                    .font(.caption)
                    .monospacedDigit()
                }
                Picker("History interval", selection: Binding(get: { settings.chart_buckets }, set: { preferences.set("chart_buckets", $0, writable: writable) })) {
                    Text("2 min").tag(60); Text("10 min").tag(300); Text("20 min").tag(600)
                }
                .labelsHidden()
                .controlSize(.small)
                .frame(width: 82)

                Button {
                    paused = paused == nil ? history : nil
                } label: {
                    Image(systemName: paused == nil ? "pause.fill" : "play.fill")
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
                .help(paused == nil ? "Pause chart without stopping the monitor" : "Resume live history")
            }

            if shared {
                plot(points: points, extent: extent, download: true, upload: true, mirrored: true, showXAxis: true).frame(height: 130)
            } else {
                if download { plot(points: points, extent: extent, download: true, upload: false, mirrored: false, showXAxis: !upload).frame(height: upload ? 68 : 130) }
                if upload { plot(points: points, extent: extent, download: false, upload: true, mirrored: false, showXAxis: true).frame(height: download ? 76 : 130) }
            }

            if points.isEmpty {
                Text("No recorded samples yet; history fills as traffic is measured.")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            } else {
                DisclosureGroup(isExpanded: $showData) {
                    VStack(alignment: .leading, spacing: 6) {
                        HStack {
                            Slider(
                                value: Binding(
                                    get: { Double(min(pinnedInspect ?? max(0, points.count - 1), points.count - 1)) },
                                    set: { pinnedInspect = Int($0.rounded()) }
                                ),
                                in: 0...Double(max(1, points.count - 1)),
                                step: 1
                            )
                            .accessibilityLabel("Inspect history sample")
                            if pinnedInspect != nil {
                                Button("Live") { pinnedInspect = nil }.controlSize(.mini)
                            }
                        }
                        ScrollView {
                            LazyVStack(alignment: .leading, spacing: 2) {
                                ForEach(points.reversed()) { point in
                                    Text("\(-point.secondsAgo)s ago · Download \(point.down.map { nativeTrafficText($0, bits: settings.bits, rate: true) } ?? "—") · Upload \(point.up.map { nativeTrafficText($0, bits: settings.bits, rate: true) } ?? "—")")
                                        .font(.caption2).monospacedDigit().foregroundStyle(.secondary).textSelection(.enabled)
                                }
                            }
                        }.frame(maxHeight: 90)
                    }
                    .padding(.top, 4)
                } label: {
                    HStack {
                        Text("History data & scrubber")
                        Spacer()
                        Text(shared ? "Shared mirrored scale" : "Independent scales")
                            .foregroundStyle(.tertiary)
                    }
                    .font(.caption)
                    .foregroundStyle(.secondary)
                }
            }
        }
        .padding(12)
        .nativeContentCard(cornerRadius: 12)
        .onChange(of: selection) { _ in paused = nil; hoverInspect = nil; pinnedInspect = nil }
    }

    private func plot(points: [NativeHistoryPoint], extent: Double, download: Bool, upload: Bool, mirrored: Bool, showXAxis: Bool) -> some View {
        let top = mirrored ? extent : max(1, points.reduce(0.0) { max($0, (download ? $1.down : $1.up) ?? 0) })
        return Chart {
            RuleMark(y: .value("Zero", 0)).foregroundStyle(.secondary.opacity(0.25))
            ForEach(points) { point in
                if download, let value = point.down {
                    AreaMark(
                        x: .value("Seconds ago", point.secondsAgo),
                        yStart: .value("Zero", 0),
                        yEnd: .value("Download", value),
                        series: .value("Direction", "Download-\(point.downSegment)")
                    )
                    .foregroundStyle(
                        LinearGradient(
                            colors: [downColor.opacity(0.28), downColor.opacity(0.02)],
                            startPoint: .top,
                            endPoint: .bottom
                        )
                    )
                    LineMark(
                        x: .value("Seconds ago", point.secondsAgo),
                        y: .value("Download", value),
                        series: .value("Direction", "Download-\(point.downSegment)")
                    )
                    .foregroundStyle(downColor)
                    .lineStyle(StrokeStyle(lineWidth: 1.75))
                }
                if upload, let value = point.up {
                    let yVal = mirrored ? -value : value
                    AreaMark(
                        x: .value("Seconds ago", point.secondsAgo),
                        yStart: .value("Zero", 0),
                        yEnd: .value("Upload", yVal),
                        series: .value("Direction", "Upload-\(point.upSegment)")
                    )
                    .foregroundStyle(
                        LinearGradient(
                            colors: mirrored ? [upColor.opacity(0.02), upColor.opacity(0.26)] : [upColor.opacity(0.26), upColor.opacity(0.02)],
                            startPoint: .top,
                            endPoint: .bottom
                        )
                    )
                    LineMark(
                        x: .value("Seconds ago", point.secondsAgo),
                        y: .value("Upload", yVal),
                        series: .value("Direction", "Upload-\(point.upSegment)")
                    )
                    .foregroundStyle(upColor)
                    .lineStyle(StrokeStyle(lineWidth: 1.75))
                }
            }
            if let activeInspect, !points.isEmpty {
                RuleMark(x: .value("Inspected sample", points[min(activeInspect, points.count - 1)].secondsAgo))
                    .foregroundStyle(.secondary.opacity(0.6))
                    .lineStyle(StrokeStyle(lineWidth: 1, dash: [3, 3]))
            }
        }
        .chartXScale(domain: (-settings.chart_buckets * 2)...0)
        .chartYScale(domain: (mirrored ? -top : 0)...top)
        .chartXAxis(showXAxis ? .visible : .hidden)
        .chartXAxis {
            AxisMarks(values: [-settings.chart_buckets * 2, -settings.chart_buckets, 0]) { value in
                AxisGridLine(stroke: StrokeStyle(lineWidth: 0.5, dash: [2, 3])).foregroundStyle(.secondary.opacity(0.2))
                AxisValueLabel {
                    if let seconds = value.as(Int.self) {
                        Text(seconds == 0 ? "Now" : "\(-seconds / 60)m ago")
                            .font(.caption2)
                            .foregroundStyle(.secondary)
                    }
                }
            }
        }
        .chartYAxis {
            AxisMarks(values: mirrored ? [-top, 0, top] : [0, top]) { value in
                AxisGridLine(stroke: StrokeStyle(lineWidth: 0.5, dash: [2, 3])).foregroundStyle(.secondary.opacity(0.2))
                AxisValueLabel {
                    if let value = value.as(Double.self) {
                        Text(nativeTrafficText(abs(value), bits: settings.bits, rate: true))
                            .font(.caption2)
                            .monospacedDigit()
                            .foregroundStyle(.secondary)
                    }
                }
            }
        }
        .chartOverlay { proxy in
            GeometryReader { geometry in
                Rectangle().fill(.clear).contentShape(Rectangle())
                    .onContinuousHover { phase in
                        switch phase {
                        case let .active(location):
                            updateInspection(location.x - geometry[proxy.plotAreaFrame].minX, proxy: proxy, points: points)
                        case .ended:
                            hoverInspect = nil
                        }
                    }
            }
        }
        .accessibilityLabel(mirrored ? "Mirrored download and upload history on a shared scale" : download ? "Download history" : "Upload history")
    }

    private func updateInspection(_ x: CGFloat, proxy: ChartProxy, points: [NativeHistoryPoint]) {
        guard let seconds: Int = proxy.value(atX: x), !points.isEmpty else { return }
        hoverInspect = points.indices.min { abs(points[$0].secondsAgo - seconds) < abs(points[$1].secondsAgo - seconds) }
    }

    private func legend(_ text: String, color: Color) -> some View {
        HStack(spacing: 4) {
            Circle().fill(color).frame(width: 7, height: 7).accessibilityHidden(true)
            Text(text)
        }
        .accessibilityElement(children: .combine)
    }
}
