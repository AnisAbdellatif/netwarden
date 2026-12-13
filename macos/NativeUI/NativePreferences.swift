import Foundation
import SwiftUI

struct NativePreferenceValues: Codable, Equatable {
    var zoom = 1.0
    var bits = false
    var with_chart = true
    var more_columns = false
    var chart_buckets = 300
    var chart_stream = "Both"
    var chart_shared_axis = false
    var beta = false

    static let zooms = [0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75]
    private enum CodingKeys: String, CodingKey {
        case zoom, bits, with_chart, more_columns, chart_buckets, chart_stream, chart_shared_axis, beta
    }

    init() {}
    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        if c.contains(.zoom) { zoom = try c.decode(Double.self, forKey: .zoom) }
        if c.contains(.bits) { bits = try c.decode(Bool.self, forKey: .bits) }
        if c.contains(.with_chart) { with_chart = try c.decode(Bool.self, forKey: .with_chart) }
        if c.contains(.more_columns) { more_columns = try c.decode(Bool.self, forKey: .more_columns) }
        if c.contains(.chart_buckets) { chart_buckets = try c.decode(Int.self, forKey: .chart_buckets) }
        if c.contains(.chart_stream) { chart_stream = try c.decode(String.self, forKey: .chart_stream) }
        if c.contains(.chart_shared_axis) { chart_shared_axis = try c.decode(Bool.self, forKey: .chart_shared_axis) }
        if c.contains(.beta) { beta = try c.decode(Bool.self, forKey: .beta) }
        guard Self.zooms.contains(where: { abs($0 - zoom) < 0.0001 }),
              [60, 300, 600].contains(chart_buckets),
              ["Both", "Download", "Upload"].contains(chart_stream) else {
            throw DecodingError.dataCorrupted(.init(codingPath: [], debugDescription: "Unsupported Activity preference value"))
        }
        // Rust f32 serialization may not be the exact Double used by a Picker tag.
        zoom = Self.zooms.first(where: { abs($0 - zoom) < 0.0001 }) ?? 1
    }
}

@MainActor final class NativePreferences: ObservableObject {
    static let shared = NativePreferences()
    @Published private(set) var values = NativePreferenceValues()
    @Published private(set) var error: String?
    private var file: URL?

    func load(directory: String) {
        let next = URL(fileURLWithPath: directory, isDirectory: true).appendingPathComponent("ui.json")
        guard next != file else { return }
        file = next
        do {
            values = try Self.read(next).1
            error = nil
        } catch {
            values = NativePreferenceValues()
            self.error = "Cannot read ui.json. Existing settings have not been changed. \(error.localizedDescription)"
        }
    }

    func set(_ key: String, _ value: Any, writable: Bool) {
        guard ["zoom", "bits", "with_chart", "more_columns", "chart_buckets", "chart_stream", "chart_shared_axis", "beta"].contains(key) else { return }
        if !writable {
            guard key != "beta" else {
                error = "Update channel cannot be changed in a read-only session."
                return
            }
            // Display-only preferences update in memory without touching disk in read-only sessions.
            if let encoded = try? JSONEncoder().encode(values),
               var document = (try? JSONSerialization.jsonObject(with: encoded)) as? [String: Any] {
                document[key] = value
                if let data = try? JSONSerialization.data(withJSONObject: document),
                   let next = try? JSONDecoder().decode(NativePreferenceValues.self, from: data) {
                    values = next
                }
            }
            return
        }
        guard geteuid() != 0 else {
            error = "Preferences cannot be saved as root. Launch NetWarden as the logged-in user."
            return
        }
        guard let file else {
            error = "Settings are read-only in this session."
            return
        }
        do {
            // Re-read before each edit, retaining keys written by the other frontend.
            var document = try Self.read(file).0
            document[key] = value
            let data = try JSONSerialization.data(withJSONObject: document, options: [.prettyPrinted, .sortedKeys])
            let next = try JSONDecoder().decode(NativePreferenceValues.self, from: data)
            try data.write(to: file, options: .atomic)
            values = next
            error = nil
        } catch {
            self.error = "Settings were not saved. \(error.localizedDescription)"
        }
    }

    private static func read(_ file: URL) throws -> ([String: Any], NativePreferenceValues) {
        let data: Data
        do { data = try Data(contentsOf: file) }
        catch let error as CocoaError where error.code == .fileReadNoSuchFile {
            return ([:], NativePreferenceValues())
        }
        guard let object = try JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            throw CocoaError(.propertyListReadCorrupt)
        }
        return (object, try JSONDecoder().decode(NativePreferenceValues.self, from: data))
    }
}

struct NativePreferencesView: View {
    @ObservedObject var store: NativeStore
    @ObservedObject private var preferences = NativePreferences.shared
    @State private var capacityMode = "Peak"
    @State private var capacityDown = ""
    @State private var capacityUp = ""
    @State private var lastLoadedPriority: NativePrioritySettings?
    @State private var capacityError: String?
    private var writable: Bool { store.snapshot?.writable == true && store.controlsEnabled }

    var body: some View {
        Form {
            Section("Activity") {
                Toggle("Use bits instead of bytes", isOn: binding("bits", \.bits))
                Toggle("Show totals and connection columns", isOn: binding("more_columns", \.more_columns))
                Picker("Content zoom", selection: binding("zoom", \.zoom)) {
                    ForEach(NativePreferenceValues.zooms, id: \.self) { zoom in
                        Text("\(Int((zoom * 100).rounded()))%").tag(zoom)
                    }
                }
            }
            Section("Traffic chart") {
                Toggle("Show traffic chart", isOn: binding("with_chart", \.with_chart))
                Picker("History", selection: binding("chart_buckets", \.chart_buckets)) {
                    Text("2 minutes").tag(60)
                    Text("10 minutes").tag(300)
                    Text("20 minutes").tag(600)
                }
                Picker("Stream", selection: binding("chart_stream", \.chart_stream)) {
                    Text("Upload and Download").tag("Both")
                    Text("Download").tag("Download")
                    Text("Upload").tag("Upload")
                }
                Toggle("Use a shared traffic scale", isOn: binding("chart_shared_axis", \.chart_shared_axis))
                Text("Separate scales use separate plots; a shared scale mirrors upload below zero.")
                    .font(.caption).foregroundStyle(.secondary)
            }
            Section("Priority capacity") {
                Picker("Capacity mode", selection: $capacityMode) {
                    Text("Measured peak").tag("Peak")
                    Text("Manual").tag("Manual")
                    Text("Delay-based").tag("Delay")
                }
                if capacityMode == "Manual" {
                    TextField("Download (Mbit/s)", text: $capacityDown)
                    TextField("Upload (Mbit/s)", text: $capacityUp)
                }
                HStack {
                    Text(capacityMode == "Delay" ? "Probes internet latency with a small DNS query every half second." : capacityMode == "Peak" ? "Uses the highest recent total speed." : "Enter both line speeds in Mbit/s.")
                        .font(.caption).foregroundStyle(.secondary)
                    Spacer()
                    Button("Apply", action: savePriorityCapacity)
                }
                if let capacityError {
                    Text(capacityError).font(.caption).foregroundStyle(.red)
                }
            }
            .disabled(!writable)
            Section("Updates") {
                Toggle("Include beta releases", isOn: binding("beta", \.beta))
                    .disabled(!writable)
            }
            Section {
                Text("System appearance follows macOS. Remote access, custom themes, tray behavior and connection-history columns are not configurable here.")
                    .foregroundStyle(.secondary)
            }
        }
        .formStyle(.grouped)
        .overlay(alignment: .bottomLeading) {
            if let error = preferences.error {
                Label(error, systemImage: "exclamationmark.triangle").padding()
            } else if !writable {
                Label("Read-only session: display changes apply to this session only.", systemImage: "eye").font(.caption).foregroundStyle(.secondary).padding()
            }
        }
        .frame(minWidth: 460, minHeight: 540)
        .onAppear {
            load()
            loadPriorityCapacity()
        }
        .onChange(of: store.snapshot?.config_dir) { _ in load() }
        .onChange(of: store.snapshot?.priority) { _ in loadPriorityCapacity() }
    }

    private func load() {
        if let directory = store.snapshot?.config_dir { preferences.load(directory: directory) }
    }

    private func loadPriorityCapacity() {
        guard let p = store.snapshot?.priority, p != lastLoadedPriority else { return }
        lastLoadedPriority = p
        capacityMode = p.mode.rawValue
        capacityDown = String(Double(p.down) / 125_000)
        capacityUp = String(Double(p.up) / 125_000)
    }

    private func savePriorityCapacity() {
        guard writable, let p = store.snapshot?.priority else { return }
        guard ["Manual", "Peak", "Delay"].contains(capacityMode) else { capacityError = "Choose a capacity mode."; return }
        var download = p.down, upload = p.up
        if capacityMode == "Manual" {
            guard let d = Double(capacityDown), let u = Double(capacityUp), d.isFinite, u.isFinite,
                  d * 125_000 >= 1, u * 125_000 >= 1,
                  d * 125_000 <= Double(UInt32.max), u * 125_000 <= Double(UInt32.max) else {
                capacityError = "Enter positive download and upload speeds no greater than 34359.73836 Mbit/s."
                return
            }
            download = UInt32(d * 125_000)
            upload = UInt32(u * 125_000)
        }
        capacityError = nil
        store.send("set_priority_settings", ["settings": ["mode": capacityMode, "down": download, "up": upload]])
    }
    private func binding<Value>(_ key: String, _ path: KeyPath<NativePreferenceValues, Value>) -> Binding<Value> {
        Binding(get: { preferences.values[keyPath: path] }, set: { preferences.set(key, $0, writable: writable) })
    }
}

struct NativeContentZoom: ViewModifier {
    @ObservedObject private var preferences = NativePreferences.shared
    func body(content: Content) -> some View {
        GeometryReader { proxy in
            content
                .frame(width: proxy.size.width / preferences.values.zoom, height: proxy.size.height / preferences.values.zoom)
                .scaleEffect(preferences.values.zoom, anchor: .topLeading)
        }
    }
}
