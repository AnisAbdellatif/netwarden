import Foundation

// Keep unknown fields and reread before every edit; corrupt data must never become an empty overwrite.
struct NativeSavedViews {
    var filters: [String: String] = [:]
    var quotas: [String: UInt64] = [:]
    private var document: [String: Any] = [:]

    static func load(_ url: URL) throws -> Self {
        guard FileManager.default.fileExists(atPath: url.path) else { return Self() }
        let data = try Data(contentsOf: url)
        guard let root = try JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            throw failure("views.json must contain a JSON object; existing data was not changed.")
        }
        var result = Self(); result.document = root
        if let filters = root["filters"] {
            result.filters = try JSONDecoder().decode([String: String].self, from: JSONSerialization.data(withJSONObject: filters, options: [.fragmentsAllowed]))
        }
        if let quotas = root["quotas"] {
            result.quotas = try JSONDecoder().decode([String: UInt64].self, from: JSONSerialization.data(withJSONObject: quotas, options: [.fragmentsAllowed]))
        }
        return result
    }

    static func update(_ url: URL, writable: Bool, change: (inout Self) throws -> Void) throws -> Self {
        guard geteuid() != 0 else { throw failure("Saved views cannot be changed as root. Launch NetWarden as the logged-in user.") }
        guard writable else { throw failure("This session is read-only.") }
        var latest = try load(url)
        try change(&latest)
        latest.document["filters"] = latest.filters
        latest.document["quotas"] = latest.quotas
        let data = try JSONSerialization.data(withJSONObject: latest.document, options: [.prettyPrinted, .sortedKeys])
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        try data.write(to: url, options: .atomic)
        return latest
    }

    static func mibBytes(_ text: String) -> UInt64? {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, trimmed.utf8.allSatisfy({ $0 >= 48 && $0 <= 57 }), let value = UInt64(trimmed), value > 0 else { return nil }
        let (bytes, overflow) = value.multipliedReportingOverflow(by: 1_048_576)
        return overflow ? nil : bytes
    }

    static func failure(_ text: String) -> NSError { NSError(domain: "NetWarden.SavedViews", code: 1, userInfo: [NSLocalizedDescriptionKey: text]) }

    // Fixture-only self-check: caller supplies an empty temporary directory, never the live config path.
    static func fixtureCheck(in directory: URL) throws {
        let url = directory.appendingPathComponent("views.json")
        assert(mibBytes(" 2 ") == 2_097_152)
        for value in ["0", "-3", "0.5", "+1", "18446744073709551615"] { assert(mibBytes(value) == nil) }
        try Data("{\"filters\":{\"Work\":\"browser\"},\"quotas\":{\"/app\":2097152},\"future\":true}".utf8).write(to: url)
        let saved = try update(url, writable: true) { $0.filters["New"] = "mail"; $0.quotas["/other"] = UInt64.max }
        assert(saved.filters["Work"] == "browser" && saved.quotas["/app"] == 2_097_152)
        let loaded = try load(url)
        assert(loaded.quotas["/other"] == UInt64.max)
        let root = try JSONSerialization.jsonObject(with: Data(contentsOf: url)) as! [String: Any]
        assert(root["future"] as? Bool == true)
        let before = try Data(contentsOf: url)
        do { _ = try update(url, writable: false) { $0.filters.removeAll() }; assertionFailure("Read-only write accepted") } catch { }
        let afterReadOnly = try Data(contentsOf: url)
        assert(afterReadOnly == before)
        for invalid in ["{broken", "[]", "{\"quotas\":{\"/app\":-1}}", "{\"quotas\":{\"/app\":true}}", "{\"filters\":null}"] {
            let data = Data(invalid.utf8); try data.write(to: url)
            do { _ = try update(url, writable: true) { $0.filters["Lost"] = "no" }; assertionFailure("Malformed data accepted") } catch { }
            let unchanged = try Data(contentsOf: url)
            assert(unchanged == data)
        }
    }
}

#if NETWARDEN_SWIFTUI && !NATIVE_VIEWS_TEST
import SwiftUI

struct NativeAuxiliaryView: View {
    @ObservedObject var store: NativeStore
    let section: NativeSection
    // Parent applies the query, switches Activity visibility to All, and opens Activity.
    var onApplyFilter: ((String) -> Void)? = nil
    @ObservedObject private var preferences = NativePreferences.shared
    @State private var search = ""
    @State private var saved = NativeSavedViews()
    @State private var fileError: String?
    @State private var filterSelection: String?
    @State private var filterEditor = false
    @State private var originalFilter: String?
    @State private var filterName = ""
    @State private var filterQuery = ""
    @State private var pendingRemoval: String?
    @State private var quotaApp = ""
    @State private var quotaMiB = "1024"

    private var writable: Bool { store.snapshot?.writable == true }
    private var selectedFilter: String? {
        guard let selection = filterSelection, selection.hasPrefix("saved:") else { return nil }
        return String(selection.dropFirst(6))
    }
    private var viewsURL: URL? {
        guard let dir = store.snapshot?.config_dir, !dir.isEmpty else { return nil }
        return URL(fileURLWithPath: dir, isDirectory: true).appendingPathComponent("views.json")
    }
    private func matches(_ name: String, _ detail: String) -> Bool {
        search.isEmpty || name.localizedCaseInsensitiveContains(search) || detail.localizedCaseInsensitiveContains(search)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            if let fileError { Text(fileError).foregroundStyle(.red).textSelection(.enabled) }
            switch section {
            case .filters: filterList
            case .networks: networkList
            case .quotas: quotaList
            default: Text("Choose a section in the sidebar.").foregroundStyle(.secondary)
            }
        }
        .padding(14)
        .searchable(text: $search, placement: .toolbar, prompt: "Search names or paths")
        .task(id: viewsURL) { if section == .filters { reloadSaved() } }
        .onChange(of: section) { _ in
            search = ""; pendingRemoval = nil
            if section == .filters { reloadSaved() } else { fileError = nil }
        }
        .sheet(isPresented: $filterEditor) { filterForm }
        .confirmationDialog(section == .filters ? "Remove this saved filter?" : "Remove this usage budget?", isPresented: Binding(get: { pendingRemoval != nil }, set: { if !$0 { pendingRemoval = nil } })) {
            Button("Remove", role: .destructive) {
                if let key = pendingRemoval {
                    if section == .filters {
                        persist { $0.filters.removeValue(forKey: key) }
                    } else {
                        store.send("set_quota", ["key": key, "bytes": NSNull()])
                    }
                }
                pendingRemoval = nil
            }
        }
    }

    private var filterList: some View {
        VStack(alignment: .leading, spacing: 12) {
            List(selection: $filterSelection) {
                ForEach([("Any", "All applications"), ("Internet", "Internet traffic"), ("LocalNetwork", "Local network traffic")], id: \.0) { name, detail in
                    if matches(name, detail) {
                        HStack { Text(name); Spacer(); Text(detail).foregroundStyle(.secondary) }.tag("builtin:" + name)
                    }
                }
                ForEach(saved.filters.keys.sorted(), id: \.self) { name in
                    if matches(name, saved.filters[name] ?? "") {
                        HStack { Text(name); Spacer(); Text(saved.filters[name] ?? "").foregroundStyle(.secondary) }.tag("saved:" + name)
                    }
                }
            }
            HStack {
                Button("Add filter") { originalFilter = nil; filterName = ""; filterQuery = ""; filterEditor = true }.disabled(!writable || fileError != nil)
                Button("Edit filter") {
                    originalFilter = selectedFilter; filterName = selectedFilter ?? ""; filterQuery = saved.filters[filterName] ?? ""; filterEditor = true
                }.disabled(!writable || saved.filters[selectedFilter ?? ""] == nil || fileError != nil)
                Button("Remove filter…", role: .destructive) { pendingRemoval = selectedFilter }
                    .disabled(!writable || saved.filters[selectedFilter ?? ""] == nil || fileError != nil)
                Spacer()
                Button("Show in Activity") {
                    if let query = saved.filters[selectedFilter ?? ""] { onApplyFilter?(query) }
                    else if filterSelection == "builtin:Any" { onApplyFilter?("") }
                }.disabled(onApplyFilter == nil || (saved.filters[selectedFilter ?? ""] == nil && filterSelection != "builtin:Any"))
            }
            .padding(.horizontal, 12).padding(.vertical, 8)
            .nativeGlassCard(cornerRadius: 10)
            Text("Saved filters search application names and paths; they do not carry rules. Internet and LocalNetwork describe traffic zones, not application search queries.").font(.caption).foregroundStyle(.secondary)
        }
    }

    private var filterForm: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text("Activity filter").font(.title2)
            TextField("Filter name", text: $filterName)
            TextField("App name or path contains…", text: $filterQuery)
            if let fileError { Text(fileError).foregroundStyle(.red) }
            HStack {
                Spacer(); Button("Cancel") { filterEditor = false }.keyboardShortcut(.cancelAction)
                Button("Save filter") {
                    let name = filterName.trimmingCharacters(in: .whitespacesAndNewlines)
                    let query = filterQuery.trimmingCharacters(in: .whitespacesAndNewlines)
                    persist {
                        guard !name.isEmpty, !query.isEmpty else { throw NativeSavedViews.failure("Enter a name and a search query.") }
                        guard $0.filters[name] == nil || name == originalFilter else { throw NativeSavedViews.failure("That filter name is already used.") }
                        if let old = originalFilter { $0.filters.removeValue(forKey: old) }
                        $0.filters[name] = query
                    }
                    if fileError == nil { filterSelection = "saved:" + name; filterEditor = false }
                }.keyboardShortcut(.defaultAction).disabled(!writable)
            }
        }.padding(24).frame(width: 440)
    }

    private var networkList: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                if let s = store.snapshot {
                    HStack(spacing: 12) {
                        VStack(alignment: .leading, spacing: 6) {
                            HStack(spacing: 6) {
                                NativeIconBadge(systemImage: "globe", color: .teal, size: 22)
                                Text("Internet").font(.subheadline.weight(.semibold))
                            }
                            HStack(spacing: 14) {
                                Label(rate(s.internet_down), systemImage: "arrow.down.circle.fill").foregroundStyle(NativeTheme.download).monospacedDigit()
                                Label(rate(s.internet_up), systemImage: "arrow.up.circle.fill").foregroundStyle(NativeTheme.upload).monospacedDigit()
                            }.font(.callout.weight(.medium))
                        }
                        .padding(12).frame(maxWidth: .infinity, alignment: .leading)
                        .nativeContentCard(cornerRadius: 12)

                        VStack(alignment: .leading, spacing: 6) {
                            HStack(spacing: 6) {
                                NativeIconBadge(systemImage: "network", color: .indigo, size: 22)
                                Text("Local Network").font(.subheadline.weight(.semibold))
                            }
                            HStack(spacing: 14) {
                                Label(rate(s.local_down), systemImage: "arrow.down.circle.fill").foregroundStyle(NativeTheme.download).monospacedDigit()
                                Label(rate(s.local_up), systemImage: "arrow.up.circle.fill").foregroundStyle(NativeTheme.upload).monospacedDigit()
                            }.font(.callout.weight(.medium))
                        }
                        .padding(12).frame(maxWidth: .infinity, alignment: .leading)
                        .nativeContentCard(cornerRadius: 12)
                    }

                    HStack(alignment: .top, spacing: 14) {
                        VStack(alignment: .leading, spacing: 10) {
                            Text("Network Adapters").font(.headline)
                            let visibleInterfaces = s.interfaces.filter { matches($0.name, $0.description) }
                            if visibleInterfaces.isEmpty { Text("No matching network adapters were reported.").foregroundStyle(.secondary) }
                            ForEach(Array(visibleInterfaces.enumerated()), id: \.offset) { idx, item in
                                if idx > 0 { Divider() }
                                HStack {
                                    VStack(alignment: .leading, spacing: 2) {
                                        Text(item.name).font(.callout.weight(.semibold))
                                        Text(item.description).font(.caption).foregroundStyle(.secondary)
                                    }
                                    Spacer()
                                    NativeStatusBadge(text: item.active ? "Active" : "Inactive", color: item.active ? .green : .secondary)
                                }
                            }
                        }
                        .padding(14)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .nativeContentCard(cornerRadius: 12)

                        VStack(alignment: .leading, spacing: 10) {
                            Text("Remote Addresses").font(.headline)
                            if let peers = s.peers {
                                let visiblePeers = peers.filter { matches($0.address, $0.local ? "Local Network (LAN)" : "Internet") }
                                if visiblePeers.isEmpty { Text("No current remote addresses were reported.").foregroundStyle(.secondary) }
                                ForEach(Array(visiblePeers.enumerated()), id: \.offset) { idx, peer in
                                    if idx > 0 { Divider() }
                                    HStack {
                                        Text(peer.address).font(.callout).monospacedDigit().textSelection(.enabled)
                                        Spacer()
                                        NativeStatusBadge(text: peer.local ? "LAN" : "Internet", color: peer.local ? .indigo : .teal, dot: false)
                                        Text("\(peer.connections) conn").font(.caption).foregroundStyle(.secondary).monospacedDigit()
                                    }
                                }
                            } else {
                                Text("Remote-address summaries are unavailable in this snapshot.").font(.caption).foregroundStyle(.secondary)
                            }
                        }
                        .padding(14)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .nativeContentCard(cornerRadius: 12)
                    }
                } else { Text("Waiting for network adapters.").foregroundStyle(.secondary) }
            }
        }
    }

    private var quotaList: some View {
        let quotas = store.snapshot?.activeQuotas ?? [:]
        let quotaOn = store.snapshot?.quotaOn ?? false
        return VStack(alignment: .leading, spacing: 12) {
            NativePolicySwitches(store: store)
            Text(quotaOn
                ? "Quota enforcement is on: applications that reach their budget are blocked until totals are reset or the budget is raised."
                : "Quota enforcement is off: budgets are tracked visually and will block once Quota is turned on."
            ).font(.callout).foregroundStyle(.secondary)
            if let s = store.snapshot, !nativeReady(s.status.monitor.state) {
                Text("Live per-app measurements are unavailable; showing recorded totals.").foregroundStyle(.secondary)
            }
            VStack(alignment: .leading, spacing: 6) {
                HStack {
                    Picker("Application", selection: $quotaApp) {
                        Text("Choose an application").tag("")
                        ForEach((store.snapshot?.apps ?? []).sorted { $0.name < $1.name }) { app in Text(app.name).tag(app.key) }
                    }
                    TextField("Whole MiB", text: $quotaMiB).frame(width: 120).accessibilityLabel("Budget in whole mebibytes")
                    Button("Set budget") {
                        guard let budget = NativeSavedViews.mibBytes(quotaMiB), store.snapshot?.apps.contains(where: { $0.key == quotaApp }) == true else {
                            fileError = "Choose an application and enter a positive whole number of MiB without overflow."; return
                        }
                        fileError = nil
                        store.send("set_quota", ["key": quotaApp, "bytes": budget])
                    }.disabled(NativeSavedViews.mibBytes(quotaMiB) == nil || quotaApp.isEmpty)
                }.disabled(!writable)
                Text("Budget must be a positive whole number of MiB (1 MiB = 1,048,576 bytes).").font(.caption).foregroundStyle(.secondary)
            }
            .padding(12)
            .nativeContentCard(cornerRadius: 12)
            List {
                ForEach(quotas.keys.sorted(), id: \.self) { key in
                    let app = store.snapshot?.apps.first { $0.key == key }
                    if matches(app?.name ?? key, key), let budget = quotas[key] {
                        VStack(alignment: .leading, spacing: 6) {
                            HStack {
                                if let app {
                                    Image(nsImage: NativeAppIconCache.icon(for: app.path))
                                        .resizable().interpolation(.high).frame(width: 18, height: 18).accessibilityHidden(true)
                                }
                                Text(app?.name ?? key).font(.headline).help(key)
                                Spacer()
                                Button("Remove…", role: .destructive) { pendingRemoval = key }.disabled(!writable)
                            }
                            if let app {
                                let sum = app.total_in.addingReportingOverflow(app.total_out)
                                let used = sum.overflow ? UInt64.max : sum.partialValue
                                let ratio = budget > 0 ? min(1.0, Double(used) / Double(budget)) : 1.0
                                ProgressView(value: ratio)
                                    .tint(ratio >= 1.0 ? .red : ratio >= 0.8 ? .orange : .pink)
                                Text("\(bytes(used)) / \(bytes(budget))\(used >= budget ? (quotaOn ? " — blocked (quota reached)" : " — budget reached") : "")")
                                    .font(.caption).monospacedDigit()
                                    .foregroundStyle(used >= budget ? .red : .secondary)
                            } else { Text("No measurements for this application. Budget: " + bytes(budget)).foregroundStyle(.secondary) }
                        }.padding(.vertical, 4)
                    }
                }
            }.overlay { if quotas.isEmpty { Text("No usage budgets. Choose an application and set a budget above.").foregroundStyle(.secondary) } }
        }
    }

    private func reloadSaved() {
        guard let url = viewsURL else { return }
        do { saved = try NativeSavedViews.load(url); fileError = nil }
        catch { fileError = "Could not read saved views: \(error.localizedDescription). Existing data was not changed." }
    }

    private func persist(_ change: (inout NativeSavedViews) throws -> Void) {
        guard let url = viewsURL else { fileError = "Configuration directory is unavailable."; return }
        do { saved = try NativeSavedViews.update(url, writable: writable, change: change); fileError = nil }
        catch { fileError = "Could not save views: " + error.localizedDescription }
    }

    private func bytes(_ value: UInt64) -> String {
        nativeTrafficText(Double(value), bits: preferences.values.bits)
    }
    private func rate(_ value: Double) -> String {
        nativeTrafficText(value, bits: preferences.values.bits, rate: true)
    }
}

struct NativeWeightRow: View {
    @ObservedObject var store: NativeStore
    let rule: NativeRule
    @State private var weight = ""
    var body: some View {
        HStack {
            Text(rule.app_name + ": " + nativeRuleLabel(rule)).help(rule.app_path)
            if !rule.enabled { Text("Disabled").foregroundStyle(.secondary) }
            Spacer()
            TextField("Weight", text: $weight).frame(width: 90).accessibilityLabel("Rule weight for " + rule.app_name)
            Button("Set weight") {
                if let value = Int32(weight.trimmingCharacters(in: .whitespacesAndNewlines)), store.snapshot?.writable == true {
                    store.send("set_weight", ["id": rule.id, "weight": value])
                }
            }.disabled(Int32(weight.trimmingCharacters(in: .whitespacesAndNewlines)) == nil)
        }
        .disabled(store.snapshot?.writable != true)
        .onAppear { weight = String(rule.weight) }
        .onChange(of: rule.weight) { weight = String($0) }
    }
}
#endif
