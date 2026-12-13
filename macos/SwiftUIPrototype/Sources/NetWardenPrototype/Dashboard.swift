import SwiftUI
import Charts

struct Dashboard: View {
    @StateObject private var telemetry = Telemetry()
    @State private var section: Section? = .activity
    @State private var search = ""
    @State private var selectedApp: String?

    enum Section: String, CaseIterable, Identifiable {
        case activity = "Activity", rules = "Rules", status = "Status"
        var id: String { rawValue }
        var symbol: String {
            switch self {
            case .activity: return "waveform.path"
            case .rules: return "list.bullet.rectangle"
            case .status: return "info.circle"
            }
        }
    }

    var body: some View {
        NavigationSplitView {
            List(Section.allCases, selection: $section) { item in
                Label(item.rawValue, systemImage: item.symbol).tag(item)
            }
            .navigationTitle("NetWarden")
            .navigationSplitViewColumnWidth(min: 155, ideal: 180, max: 230)
        } detail: {
            TimelineView(.periodic(from: .now, by: 1)) { context in
                VStack(alignment: .leading, spacing: 16) {
                    header(at: context.date)
                    switch section ?? .activity {
                    case .activity: activity
                    case .rules: rules
                    case .status: status(at: context.date)
                    }
                }
                .padding(20)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                .background(Color(nsColor: .windowBackgroundColor))
            }
            .navigationTitle((section ?? .activity).rawValue)
        }
        .task { await telemetry.run() }
        .onDisappear { telemetry.stop() }
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.willTerminateNotification)) { _ in telemetry.stop() }
        .background(WindowLifecycle(onClose: telemetry.stop))
        .frame(minWidth: 760, minHeight: 580)
    }

    private func header(at now: Date) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .firstTextBaseline) {
                Text((section ?? .activity).rawValue).font(.title2.weight(.semibold))
                Spacer()
                Text("Read-only prototype").foregroundStyle(.secondary)
                Label(telemetry.state(at: now), systemImage: telemetry.state(at: now) == "Live" ? "dot.radiowaves.left.and.right" : "exclamationmark.circle")
            }
            if let warning = telemetry.warning(at: now) {
                Label(warning, systemImage: "exclamationmark.triangle")
                    .font(.callout)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }

    private var filteredApps: [AppTraffic] {
        (telemetry.activity?.apps ?? []).filter {
            search.isEmpty || $0.name.localizedCaseInsensitiveContains(search) || $0.path.localizedCaseInsensitiveContains(search)
        }.sorted {
            $0.name == $1.name ? $0.key < $1.key : $0.name.localizedStandardCompare($1.name) == .orderedAscending
        }
    }

    private var activity: some View {
        VStack(alignment: .leading, spacing: 12) {
            TrafficTimeline(samples: telemetry.history, end: telemetry.goodAt ?? Date(), snapshot: telemetry.activity)
                .frame(height: 230)
            HStack {
                Text("Applications").font(.headline)
                Spacer()
                TextField("Search apps or paths", text: $search)
                    .textFieldStyle(.roundedBorder)
                    .frame(maxWidth: 280)
                    .accessibilityLabel("Search applications by name or path")
            }
            Table(filteredApps, selection: $selectedApp) {
                TableColumn("App") { app in Text(app.name).lineLimit(1) }
                TableColumn("Download") { app in numericRate(app.down) }.width(min: 100, ideal: 110)
                TableColumn("Upload") { app in numericRate(app.up) }.width(min: 100, ideal: 110)
                TableColumn("Connections") { app in
                    Text(app.connections.formatted()).frame(maxWidth: .infinity, alignment: .trailing)
                }.width(min: 85, ideal: 95)
            }
            .overlay {
                if filteredApps.isEmpty {
                    emptyState(search.isEmpty ? "No application traffic" : "No matching applications",
                               detail: search.isEmpty ? (telemetry.activity == nil ? "Waiting for the bundled monitor’s first sample." : "The monitor has not reported any applications yet.") : "Try another app name or path. Search is local to this table.")
                }
            }
            Text(selectedApp.flatMap { key in telemetry.activity?.apps.first { $0.key == key }?.path } ?? "Select an application to see its path.")
                .font(.caption).foregroundStyle(.secondary)
                .lineLimit(1).truncationMode(.middle).textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private func numericRate(_ value: Double) -> some View {
        Text(rateText(validRate(value))).monospacedDigit().frame(maxWidth: .infinity, alignment: .trailing)
    }

    private var rules: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Configured rules only. This prototype does not enforce blockers or limits.")
                .foregroundStyle(.secondary)
            if let snapshot = telemetry.snapshot {
                Text("Blocker configured \(snapshot.blocker_on ? "on" : "off") · Limiter configured \(snapshot.limiter_on ? "on" : "off")")
                if snapshot.rules_error != nil {
                    Label("Rules could not be read or parsed. Check NetWarden’s rules configuration, then reopen this prototype.", systemImage: "exclamationmark.triangle")
                }
            }
            Table(telemetry.snapshot?.rules ?? []) {
                TableColumn("App") { rule in Text(rule.app_name.isEmpty ? "All apps" : rule.app_name) }
                TableColumn("Rule", value: \.type)
                TableColumn("Applies to", value: \.applies_to)
                TableColumn("Value") { rule in
                    Text(rule.bytes_per_sec.map { rateText(Double($0)) } ?? rule.priority ?? "—")
                }
                TableColumn("State") { rule in Text(rule.enabled ? "Configured enabled" : "Configured disabled") }
            }
            .overlay {
                if telemetry.snapshot?.rules.isEmpty != false {
                    emptyState(telemetry.snapshot?.rules_error == nil ? "No configured rules" : "Rules unavailable",
                               detail: telemetry.snapshot == nil ? "Waiting for the feed’s first configuration snapshot." : "Rules are managed in NetWarden, not in this prototype.")
                }
            }
        }
    }

    private func status(at now: Date) -> some View {
        Form {
            SwiftUI.Section("Feed and monitor") {
                LabeledContent("Feed", value: telemetry.state(at: now))
                LabeledContent("Last received", value: telemetry.receivedAt?.formatted(date: .omitted, time: .standard) ?? "No samples received")
                LabeledContent("Last good traffic", value: telemetry.goodAt?.formatted(date: .omitted, time: .standard) ?? "No healthy samples received")
                LabeledContent("Network monitor", value: telemetry.snapshot.map { $0.monitor_error != nil ? "Unavailable" : (telemetry.state(at: now) == "Live" ? "Reporting" : "No fresh telemetry") } ?? "Waiting for feed")
                LabeledContent("Rules configuration", value: telemetry.snapshot.map { $0.rules_error == nil ? "Read successfully" : "Read or parse error" } ?? "Waiting for feed")
            }
            SwiftUI.Section("Read-only scope") {
                Text("This app reads telemetry from its bundled netwarden-swiftui-feed helper. It does not install, activate, stop, or manage the network extension, and it does not enforce or change rules.")
                Text("Closing this window stops its helper. There is no automatic reconnect. Reopen the prototype to start a new feed.")
            }
        }
        .formStyle(.grouped)
    }

    private func emptyState(_ title: String, detail: String) -> some View {
        VStack(spacing: 8) {
            Text(title).font(.headline)
            Text(detail).foregroundStyle(.secondary).multilineTextAlignment(.center)
        }.padding(24).frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

private struct PlotPoint: Identifiable {
    let id: String
    let time: Date
    let value: Double
    let segment: String
    let download: Bool
}

private struct TrafficTimeline: View {
    let samples: [TrafficSample]
    let end: Date
    let snapshot: FeedSnapshot?
    @Environment(\.colorScheme) private var colorScheme

    private var downColor: Color { colorScheme == .dark ? Color(red: 71/255, green: 155/255, blue: 241/255) : Color(red: 0, green: 89/255, blue: 166/255) }
    private var upColor: Color { colorScheme == .dark ? Color(red: 203/255, green: 126/255, blue: 39/255) : Color(red: 139/255, green: 72/255, blue: 0) }
    private var extent: Double { max(1, samples.flatMap { [$0.down, $0.up].compactMap { $0 } }.max() ?? 1) }

    private var points: [PlotPoint] {
        var result: [PlotPoint] = []
        for download in [true, false] {
            var segment = 0
            var previous: Date?
            for (index, sample) in samples.enumerated() {
                if let previous, sample.time.timeIntervalSince(previous) > 3 { segment += 1 }
                previous = sample.time
                guard let value = download ? sample.down : sample.up else { segment += 1; continue }
                result.append(PlotPoint(id: "\(download)-\(index)", time: sample.time, value: download ? value : -value, segment: "\(download)-\(segment)", download: download))
            }
        }
        return result
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Text("Two-way traffic").font(.headline)
                Spacer()
                legend("Download", rate: snapshot.map { validRate($0.total_down) } ?? nil, color: downColor, dashed: false)
                legend("Upload", rate: snapshot.map { validRate($0.total_up) } ?? nil, color: upColor, dashed: true)
            }
            Chart {
                RuleMark(y: .value("Zero", 0)).foregroundStyle(.secondary).lineStyle(StrokeStyle(lineWidth: 1))
                ForEach(points) { point in
                    LineMark(x: .value("Time", point.time), y: .value("Bytes per second", point.value), series: .value("Direction", point.segment))
                        .foregroundStyle(point.download ? downColor : upColor)
                        .lineStyle(StrokeStyle(lineWidth: 2, dash: point.download ? [] : [5, 3]))
                        .accessibilityLabel("\(point.download ? "Download" : "Upload") at \(point.time.formatted(date: .omitted, time: .standard))")
                        .accessibilityValue(rateText(abs(point.value)))
                }
            }
            .chartXScale(domain: end.addingTimeInterval(-60)...end)
            .chartYScale(domain: -extent...extent)
            .chartYAxis {
                AxisMarks(values: [-extent, 0, extent]) { value in
                    AxisGridLine()
                    AxisValueLabel { if let number = value.as(Double.self) { Text(rateText(abs(number))).monospacedDigit() } }
                }
            }
            .chartXAxis { AxisMarks(values: .automatic(desiredCount: 4)) { _ in AxisTick(); AxisValueLabel(format: .dateTime.minute().second()) } }
            .accessibilityLabel("60-second mirrored traffic timeline. Download above zero, upload below zero; both share the same scale.")
            .overlay {
                if points.isEmpty {
                    Text(samples.isEmpty ? "Waiting for real traffic samples" : "No valid traffic rates in this interval")
                        .font(.callout).foregroundStyle(.secondary)
                }
            }
            Text("Last 60 seconds · Download above zero · Upload below zero · Gaps mean unavailable data")
                .font(.caption).foregroundStyle(.secondary)
        }
    }

    private func legend(_ name: String, rate: Double?, color: Color, dashed: Bool) -> some View {
        HStack(spacing: 6) {
            Path { path in path.move(to: .zero); path.addLine(to: CGPoint(x: 20, y: 0)) }
                .stroke(color, style: StrokeStyle(lineWidth: 2, dash: dashed ? [5, 3] : []))
                .frame(width: 20, height: 2).accessibilityHidden(true)
            Text(name)
            Text(rateText(rate)).monospacedDigit()
        }.font(.callout).accessibilityElement(children: .combine)
    }
}
