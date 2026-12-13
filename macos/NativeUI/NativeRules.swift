#if NETWARDEN_SWIFTUI
import SwiftUI

// Shared by Rules and the auxiliary screens; values come from the engine snapshot.
@MainActor
func nativeRate(_ value: UInt32?) -> String {
    value.map { nativeTrafficText(Double($0), bits: NativePreferences.shared.values.bits, rate: true) } ?? "—"
}

func nativeReady(_ state: String) -> Bool { state == "active" || state == "idle" }

struct NativePolicySwitches: View {
    @ObservedObject var store: NativeStore
    var body: some View {
        if let s = store.snapshot {
            VStack(alignment: .leading, spacing: 6) {
                HStack(spacing: 16) {
                    Toggle(isOn: Binding(get: { s.blocker_on }, set: { store.send("set_switch", ["which": "blocker", "on": $0]) })) {
                        Label("Blocker", systemImage: "hand.raised.fill")
                            .foregroundStyle(.red)
                    }
                    .toggleStyle(.switch)
                    .controlSize(.small)

                    Toggle(isOn: Binding(get: { s.limiter_on }, set: { store.send("set_switch", ["which": "limiter", "on": $0]) })) {
                        Label("Limiter", systemImage: "gauge.with.dots.needle.33percent")
                            .foregroundStyle(.orange)
                    }
                    .toggleStyle(.switch)
                    .controlSize(.small)

                    Toggle(isOn: Binding(get: { s.priorityOn }, set: { store.send("set_switch", ["which": "priority", "on": $0]) })) {
                        Label("Priority", systemImage: "arrow.up.arrow.down.circle.fill")
                            .foregroundStyle(.mint)
                    }
                    .toggleStyle(.switch)
                    .controlSize(.small)

                    Toggle(isOn: Binding(get: { s.quotaOn }, set: { store.send("set_switch", ["which": "quota", "on": $0]) })) {
                        Label("Quota", systemImage: "chart.pie.fill")
                            .foregroundStyle(.pink)
                    }
                    .toggleStyle(.switch)
                    .controlSize(.small)

                    Spacer()

                    HStack(spacing: 8) {
                        statusPill("Firewall", s.status.firewall.state)
                        statusPill("Limiter", s.status.limiter.state)
                    }
                }
                .disabled(!s.writable)
                if let reason = s.status.firewall.reason ?? s.status.limiter.reason {
                    Text(reason).font(.caption).foregroundStyle(.secondary).textSelection(.enabled)
                }
                if let hint = s.status.limiter_hint {
                    Text(hint).font(.caption).foregroundStyle(.secondary)
                }
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 9)
            .nativeGlassCard(cornerRadius: 12)
        }
    }

    private func statusPill(_ title: String, _ state: String) -> some View {
        let color: Color = state == "active" ? .green : state == "idle" ? .secondary : state == "needs_admin" ? .orange : .red
        return NativeStatusBadge(text: "\(title): \(state.replacingOccurrences(of: "_", with: " "))", color: color)
    }
}

struct NativeRulesView: View {
    @ObservedObject var store: NativeStore
    var filterQuery = ""
    var filterTrigger: UUID? = nil
    var addTrigger: UUID? = nil
    @State private var search = ""
    @State private var selection: UInt64?
    @State private var editor = false
    @State private var editing: NativeRule?
    @State private var removing: NativeRule?
    @State private var handledFilter: UUID?
    @State private var handledAdd: UUID?

    private var rules: [NativeRule] {
        (store.snapshot?.rules ?? []).filter {
            search.isEmpty || $0.app_name.localizedCaseInsensitiveContains(search) || $0.app_path.localizedCaseInsensitiveContains(search)
        }.sorted { $0.app_name == $1.app_name ? $0.id < $1.id : $0.app_name.localizedStandardCompare($1.app_name) == .orderedAscending }
    }
    private var selected: NativeRule? { store.snapshot?.rules.first { $0.id == selection } }
    private var writable: Bool { store.snapshot?.writable == true }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            NativePolicySwitches(store: store)
            rulesTable
            if let selected { NativeWeightRow(store: store, rule: selected).id(selected.id) }
            HStack {
                Button("Add rule") { editing = nil; editor = true }.disabled(!writable)
                Button("Edit rule") { editing = selected; editor = true }.disabled(selected == nil || !writable)
                Button("Remove rule…", role: .destructive) { removing = selected }.disabled(selected == nil || !writable)
                Spacer()
                Text(selected?.app_path ?? "Select a rule to edit its application, direction, or weight.")
                    .font(.caption).foregroundStyle(.secondary).lineLimit(1).truncationMode(.middle).textSelection(.enabled)
            }
        }
        .padding(14)
        .searchable(text: $search, placement: .toolbar, prompt: "Search apps or paths")
        .toolbar {
            ToolbarItem(placement: .primaryAction) {
                Button { editing = nil; editor = true } label: { Label("Add Rule", systemImage: "plus") }
                    .disabled(!writable)
                    .help("Add a new rule")
            }
        }
        .onAppear {
            applyFilterIfNeeded()
            openAddIfNeeded()
        }
        .onChange(of: filterTrigger) { _ in applyFilterIfNeeded() }
        .onChange(of: addTrigger) { _ in openAddIfNeeded() }
        .sheet(isPresented: $editor) { NativeRuleEditor(store: store, rule: editing) }
        .confirmationDialog("Remove this saved rule?", isPresented: Binding(get: { removing != nil }, set: { if !$0 { removing = nil } })) {
            Button("Remove rule", role: .destructive) {
                if writable, let r = removing { store.send("remove_rule", ["id": r.id]) }
                removing = nil
            }
        } message: { Text(removing.map { "\($0.app_name): \(nativeRuleLabel($0))" } ?? "") }
    }

    private var rulesTable: some View {
        Table(rules, selection: $selection) {
            TableColumn("Application") { r in Text(r.app_name).help(r.app_path) }
            TableColumn("Rule") { r in
                let color: Color = {
                    switch r.kind {
                    case .firewall(let action): return action == .deny ? .red : .green
                    case .limit: return .blue
                    case .priority: return .purple
                    }
                }()
                NativeStatusBadge(text: nativeRuleLabel(r), color: color, dot: false)
            }
            TableColumn("Applies to") { r in Text(nativeDirectionLabel(r.dir, firewall: nativeIsFirewall(r))) }
            TableColumn("State") { r in
                Toggle(nativeRuleState(r, snapshot: store.snapshot), isOn: Binding(get: { r.enabled }, set: {
                    store.send("enable_rule", ["id": r.id, "enabled": $0])
                })).disabled(!writable)
            }
            TableColumn("Weight") { r in Text(r.weight.formatted()).monospacedDigit() }.width(65)
        }
        .nativeTableChrome()
        .contextMenu {
            Button("Edit rule") { editing = selected; editor = true }.disabled(selected == nil || !writable)
            Button("Remove rule…", role: .destructive) { removing = selected }.disabled(selected == nil || !writable)
        }
        .onDeleteCommand {
            if writable, let selected { removing = selected }
        }
        .overlay {
            if rules.isEmpty { Text(search.isEmpty ? "No saved rules. Add a rule for a known application." : "No matching rules.").foregroundStyle(.secondary) }
        }
    }

    private func applyFilterIfNeeded() {
        guard let trigger = filterTrigger, trigger != handledFilter else { return }
        handledFilter = trigger
        search = filterQuery
        if let selectedKey = store.selectedKey,
           let match = store.snapshot?.rules.first(where: { $0.app_path.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() == selectedKey }) {
            selection = match.id
        } else {
            selection = rules.first?.id
        }
    }

    private func openAddIfNeeded() {
        guard let trigger = addTrigger, trigger != handledAdd else { return }
        handledAdd = trigger
        guard writable else { return }
        editing = nil
        editor = true
    }
}

func nativeIsFirewall(_ r: NativeRule) -> Bool {
    if case .firewall = r.kind { return true }; return false
}

@MainActor
func nativeRuleLabel(_ r: NativeRule) -> String {
    switch r.kind {
    case .limit(let rate): return "Limit " + nativeRate(rate)
    case .firewall(let action): return action.rawValue == "Deny" ? "Block" : "Allow"
    case .priority(let level): return "Priority: " + level.rawValue
    }
}

func nativeDirectionLabel(_ dir: NativeDir, firewall: Bool) -> String {
    switch dir {
    case .in: return firewall ? "Incoming connections" : "Download"
    case .out: return firewall ? "Internet access" : "Upload"
    case .both: return firewall ? "All network access" : "Download and upload"
    }
}

func nativeRuleState(_ rule: NativeRule, snapshot: NativeSnapshot?) -> String {
    guard rule.enabled else { return "Disabled" }
    guard let s = snapshot else { return "Waiting" }
    let ready: Bool
    switch rule.kind {
    case .firewall: ready = s.blocker_on && nativeReady(s.status.firewall.state)
    case .limit: ready = s.limiter_on && nativeReady(s.status.limiter.state)
    case .priority: ready = s.priorityOn && nativeReady(s.status.limiter.state)
    }
    // shortcut: the bridge does not expose per-rule precedence, so never claim this rule wins.
    return ready ? "Enabled (configured)" : "Inactive"
}

private struct NativeRuleEditor: View {
    @ObservedObject var store: NativeStore
    let rule: NativeRule?
    @ObservedObject private var preferences = NativePreferences.shared
    @Environment(\.dismiss) private var dismiss
    @State private var key = ""
    @State private var kind = "Limit"
    @State private var direction = "In"
    @State private var level = "High"
    @State private var rate = "5"
    @State private var rateUnit: NativeRateUnit = .KB
    @State private var error: String?

    private var choices: [(key: String, name: String)] {
        var choices = (store.snapshot?.apps ?? []).map { (key: $0.key, name: $0.name) }
        if let r = rule {
            let savedKey = r.app_path.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
            if !choices.contains(where: { $0.key == savedKey }) { choices.append((savedKey, r.app_name)) }
        }
        return choices.sorted { $0.name.localizedStandardCompare($1.name) == .orderedAscending }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text(rule == nil ? "Add rule" : "Edit rule").font(.title2)
            Form {
                Picker("Application", selection: $key) {
                    Text("Choose an application").tag("")
                    ForEach(choices, id: \.key) { Text($0.name).tag($0.key) }
                }
                Picker("Rule", selection: $kind) {
                    Text("Speed limit").tag("Limit"); Text("Allow").tag("Allow")
                    Text("Block").tag("Deny"); Text("Priority").tag("Priority")
                }
                if kind == "Priority" {
                    Picker("Priority", selection: $level) { ForEach(["Critical", "High", "Normal", "Low"], id: \.self) { Text($0) } }
                    Text("Applies to download and upload.").foregroundStyle(.secondary)
                } else {
                    Picker("Applies to", selection: $direction) {
                        Text(kind == "Limit" ? "Download" : "Incoming connections").tag("In")
                        Text(kind == "Limit" ? "Upload" : "Internet access").tag("Out")
                        Text(kind == "Limit" ? "Download and upload" : "All network access").tag("Both")
                    }
                }
                if kind == "Limit" {
                    NativeRateField(text: $rate, unit: $rateUnit, bits: preferences.values.bits)
                }
            }
            .disabled(store.snapshot?.writable != true)
            Text("Choose an observed application.").font(.caption).foregroundStyle(.secondary)
            if let error { Text(error).foregroundStyle(.red) }
            HStack {
                Spacer(); Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
                Button(rule == nil ? "Add rule" : "Save changes", action: save)
                    .keyboardShortcut(.defaultAction).disabled(store.snapshot?.writable != true)
            }
        }
        .padding(24).frame(width: 520)
        .onAppear {
            if let r = rule {
                key = r.app_path.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
                direction = r.dir.rawValue
                switch r.kind {
                case .limit(let value):
                    kind = "Limit"
                    let initial = nativeInitialRate(value, bits: preferences.values.bits)
                    rate = initial.text
                    rateUnit = initial.unit
                case .firewall(let action): kind = action.rawValue
                case .priority(let value): kind = "Priority"; level = value.rawValue
                }
            } else {
                let initial = nativeInitialRate(5120, bits: preferences.values.bits)
                rate = initial.text
                rateUnit = initial.unit
                if let selected = store.selectedKey, choices.contains(where: { $0.key == selected }) { key = selected }
            }
        }
    }

    private func save() {
        guard store.snapshot?.writable == true else { error = "This session is read-only."; return }
        guard !key.isEmpty, choices.contains(where: { $0.key == key }) else { error = "Choose an application first."; return }
        guard ["In", "Out", "Both"].contains(direction) else {
            error = "Choose a direction."; return
        }
        let payload: [String: Any]
        switch kind {
        case "Limit":
            guard let value = nativeParseLimit(rate, unit: rateUnit) else {
                error = "Enter a valid rate from 1 B/s to 4294967295 B/s."; return
            }
            payload = ["Limit": ["bytes_per_sec": value]]
        case "Allow", "Deny": payload = ["Firewall": ["action": kind]]
        case "Priority":
            guard ["Critical", "High", "Normal", "Low"].contains(level) else { error = "Choose a priority."; return }
            payload = ["Priority": ["level": level]]
        default: error = "Choose a rule kind."; return
        }
        var fields: [String: Any] = ["key": key, "dir": kind == "Priority" ? "Both" : direction, "kind": payload]
        if let r = rule {
            fields["id"] = r.id
            store.send("edit_rule", fields)
        } else { store.send("add_rule", fields) }
        dismiss()
    }
}
#endif
