import AppKit
import SwiftUI

struct NativeServicesSnapshot: Decodable {
    struct Doctor: Decodable {
        struct Check: Decodable {
            let name: String
            let level: String
            let detail: String
        }
        let running: Bool
        let checks: [Check]
        let saved_path: String?
        let error: String?
        let last_checked_seconds_ago: Double?
    }

    struct Updater: Decodable {
        let state: String
        let version: String?
        let error: String?
        let beta: Bool
        let eligible: Bool
    }

    let doctor: Doctor
    let updater: Updater
}

struct NativeDoctorView: View {
    let doctor: NativeServicesSnapshot.Doctor
    let writable: Bool
    let send: (String, [String: Any]) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 10) {
                if doctor.running {
                    ProgressView().controlSize(.small)
                    Text("Checking…").font(.callout)
                } else if let seconds = doctor.last_checked_seconds_ago {
                    Text("Checked \(Int(seconds)) s ago").font(.callout).foregroundStyle(.secondary)
                } else {
                    Text("No diagnostics run yet").font(.callout).foregroundStyle(.secondary)
                }
                Spacer()
                Button("Check now") { send("doctor_run", [:]) }
                    .disabled(doctor.running)
                Button("Save report") { send("doctor_save", [:]) }
                    .disabled(doctor.running || !writable)
            }
            if !doctor.checks.isEmpty {
                VStack(spacing: 0) {
                    ForEach(doctor.checks.indices, id: \.self) { index in
                        let check = doctor.checks[index]
                        if index > 0 { Divider().padding(.leading, 32) }
                        HStack(alignment: .firstTextBaseline, spacing: 10) {
                            Image(systemName: symbol(check.level))
                                .foregroundStyle(color(check.level))
                                .accessibilityLabel(check.level)
                                .frame(width: 16)
                            Text(check.name)
                                .font(.callout.weight(.semibold))
                                .frame(width: 175, alignment: .leading)
                            Text(check.detail)
                                .font(.callout)
                                .foregroundStyle(.secondary)
                                .textSelection(.enabled)
                                .fixedSize(horizontal: false, vertical: true)
                            Spacer(minLength: 0)
                        }
                        .padding(.horizontal, 10)
                        .padding(.vertical, 8)
                        .background(
                            (check.level == "warn" || check.level == "fail")
                                ? color(check.level).opacity(0.08)
                                : Color.clear
                        )
                    }
                }
                .background(Color.primary.opacity(0.03), in: RoundedRectangle(cornerRadius: 8, style: .continuous))
                .overlay {
                    RoundedRectangle(cornerRadius: 8, style: .continuous)
                        .strokeBorder(Color.primary.opacity(0.08), lineWidth: 0.75)
                        .allowsHitTesting(false)
                }
            }
            if !doctor.checks.isEmpty && doctor.checks.allSatisfy({ ["ok", "info"].contains($0.level) }) {
                Label("Everything looks fine.", systemImage: "checkmark.seal.fill")
                    .font(.callout)
                    .foregroundStyle(.green)
            }
            if let path = doctor.saved_path {
                HStack {
                    Text("Report saved: \(path)").font(.caption).textSelection(.enabled).lineLimit(1).truncationMode(.middle)
                    Spacer()
                    Button("Reveal report") {
                        NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: path)])
                    }
                    .controlSize(.small)
                }
            }
            if let error = doctor.error {
                Text("Couldn't save the report: \(error)").font(.callout).foregroundStyle(.red).textSelection(.enabled)
            }
            Text("Reports may contain app names, network addresses, network setup and recent logs. Read a report before sharing it. Reports are saved automatically when a check starts failing, at most once every 10 minutes.")
                .font(.caption).foregroundStyle(.secondary)
            if !writable {
                Text("Watch-only: checks can run, but reports cannot be saved.")
                    .font(.caption).foregroundStyle(.secondary)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func symbol(_ level: String) -> String {
        switch level {
        case "ok": return "checkmark.circle"
        case "warn", "fail": return "exclamationmark.triangle"
        default: return "info.circle"
        }
    }

    private func color(_ level: String) -> Color {
        switch level {
        case "ok": return .green
        case "warn": return .orange
        case "fail": return .red
        default: return .secondary
        }
    }
}

struct NativeUpdateBanner: View {
    let updater: NativeServicesSnapshot.Updater
    let writable: Bool
    let send: (String, [String: Any]) -> Void

    var body: some View {
        if updater.state != "idle" {
            HStack(spacing: 12) {
                if ["downloading", "installing"].contains(updater.state) {
                    ProgressView().controlSize(.small)
                }
                Text(message).textSelection(.enabled)
                Spacer()
                if ["available", "ready"].contains(updater.state) {
                    Button(updater.state == "ready" ? "Restart to update" : "Update") {
                        send("update_install", [:])
                    }
                    .disabled(!writable || !updater.eligible)
                }
                if ["available", "ready", "failed"].contains(updater.state) {
                    Button("Dismiss") { send("update_dismiss", [:]) }
                        .disabled(!writable)
                }
            }
            .padding(12)
            .background(.quaternary, in: RoundedRectangle(cornerRadius: 8))
        }
    }

    private var message: String {
        switch updater.state {
        case "available": return "NetWarden \(updater.version ?? "") is available."
        case "downloading": return "Downloading NetWarden \(updater.version ?? "")…"
        case "installing": return "Updating NetWarden…"
        case "ready": return "NetWarden \(updater.version ?? "") is ready."
        case "failed": return "Update: \(updater.error ?? "Unknown error")"
        default: return ""
        }
    }
}
