import Foundation

@main
struct HostModelTests {
    @MainActor static func main() async throws {
        let decoder = JSONDecoder()
        let encoder = JSONEncoder()
        let cases: [(String, NativeRuleKind)] = [
            (#"{"Limit":{"bytes_per_sec":4294967295}}"#, .limit(bytes_per_sec: UInt32.max)),
            (#"{"Firewall":{"action":"Deny"}}"#, .firewall(action: .deny)),
            (#"{"Priority":{"level":"Critical"}}"#, .priority(level: .critical))
        ]
        for (json, expected) in cases {
            let decoded = try decoder.decode(NativeRuleKind.self, from: Data(json.utf8))
            precondition(decoded == expected)
            let original = try JSONSerialization.jsonObject(with: Data(json.utf8)) as! NSDictionary
            let result = try JSONSerialization.jsonObject(with: encoder.encode(decoded)) as! NSDictionary
            precondition(original == result)
        }
        for invalid in [#"{}"#, #"{"Limit":{"bytes_per_sec":4294967296}}"#, #"{"Firewall":{"action":"deny"}}"#, #"{"Priority":{"level":"High"},"Limit":{"bytes_per_sec":1}}"#] {
            precondition((try? decoder.decode(NativeRuleKind.self, from: Data(invalid.utf8))) == nil)
        }
        let rule = #"{"id":18446744073709551615,"app_path":"/Applications/É.app/Contents/MacOS/É","app_name":"É","dir":"Both","kind":{"Priority":{"level":"High"}},"enabled":true,"weight":-2147483648,"created_unix":0}"#
        let decodedRule = try decoder.decode(NativeRule.self, from: Data(rule.utf8))
        precondition(decodedRule.id == UInt64.max && decodedRule.weight == Int32.min && decodedRule.dir == .both)
        let settings = try decoder.decode(NativePrioritySettings.self, from: Data(#"{"mode":"Peak","down":0,"up":4294967295}"#.utf8))
        precondition(settings.mode == .peak && settings.up == UInt32.max)
        precondition(NativeSection.allCases.count == 6)

        let fixture = #"{"version":1,"writable":true,"config_dir":"/fixture","host":"Fixture","totals_measured":true,"total_down":12,"total_up":3,"internet_down":10,"internet_up":2,"local_down":2,"local_up":1,"session_in":18446744073709551615,"session_out":0,"blocker_on":true,"limiter_on":false,"priority":{"mode":"Peak","down":0,"up":0},"status":{"monitor":{"state":"active"},"firewall":{"state":"idle"},"limiter":{"state":"idle"}},"apps":[],"rules":[],"interfaces":[],"history":[[12,3]],"connections":[{"pid":1,"proto":"TCP","local":"127.0.0.1:1","remote":"127.0.0.2:2","state":"established"}]}"#
        var snapshot = try decoder.decode(NativeSnapshot.self, from: Data(fixture.utf8))
        precondition(snapshot.services == nil && snapshot.peers == nil)
        let originalSnapshot = snapshot
        snapshot.clearSelectionDetails()
        precondition(snapshot.history.isEmpty && snapshot.connections.isEmpty)
        precondition(snapshot.total_down == 12 && snapshot.session_in == UInt64.max && snapshot.writable)
        precondition(originalSnapshot.history == [[12, 3]] && originalSnapshot.connections.count == 1)

        var enriched = try JSONSerialization.jsonObject(with: Data(fixture.utf8)) as! [String: Any]
        enriched["services"] = [
            "doctor": ["running": false, "checks": [["name": "Relay", "level": "ok", "detail": "fixture"]], "last_checked_seconds_ago": 1.5],
            "updater": ["state": "available", "version": "1.2", "beta": true, "eligible": false]
        ]
        enriched["peers"] = [["address": "::1", "local": true, "connections": 2]]
        enriched["apps"] = [[
            "key": "/app/a", "name": "A", "path": "/app/a", "active": true, "running": true,
            "down": 100.0, "up": 50.0, "total_in": 10, "total_out": 5, "connections": 2,
            "rule_status_count": 3
        ]]
        let decoded = try decoder.decode(NativeSnapshot.self, from: JSONSerialization.data(withJSONObject: enriched))
        precondition(decoded.services?.doctor.checks.first?.name == "Relay")
        precondition(decoded.services?.updater.beta == true && decoded.services?.updater.eligible == false)
        precondition(decoded.peers?.first?.address == "::1" && decoded.peers?.first?.connections == 2)
        precondition(decoded.apps.first?.ruleStatusCount == 3 && decoded.apps.first?.onlineRank == 1 && decoded.apps.first?.totalRate == 150.0)
        for json in [#"{"ok":true}"#, #"{"ok":false,"error":"partial","message":"Settings removed; extension removal failed."}"#] {
            let reply = try decoder.decode(NativeActionReply.self, from: Data(json.utf8))
            precondition(reply.ok ? reply.message == nil : reply.message != nil && reply.error == "partial")
        }

        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("netwarden-host-fixture-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: false)
        defer { try? FileManager.default.removeItem(at: directory) }
        if geteuid() == 0 {
            do {
                _ = try NativeSavedViews.update(directory.appendingPathComponent("views.json"), writable: true) { $0.filters["no"] = "write" }
                preconditionFailure("Root preferences write accepted")
            } catch { precondition(error.localizedDescription.contains("logged-in user")) }
        } else {
            try NativeSavedViews.fixtureCheck(in: directory)
        }
        #if NATIVE_HOST_STORE_TEST
        var storeFixture = enriched
        storeFixture["config_dir"] = directory.path
        fakeSnapshot = String(decoding: try JSONSerialization.data(withJSONObject: storeFixture), as: UTF8.self)
        let store = NativeStore(preview: false, admin: true)
        try await Task.sleep(nanoseconds: 150_000_000)
        precondition(store.snapshot?.writable == true)
        precondition(bridgeEvents().filter { $0 == "update_channel" }.count == 1)
        store.selectedKey = "A"
        precondition(store.snapshot?.history.isEmpty == true && store.snapshot?.connections.isEmpty == true)
        try await Task.sleep(nanoseconds: 100_000_000)
        precondition(store.snapshot?.history == [[12, 3]])
        store.selectedKey = "B"
        store.selectedKey = "A"
        precondition(store.snapshot?.connections.isEmpty == true)
        try await Task.sleep(nanoseconds: 100_000_000)
        precondition(bridgeEvents().filter { $0 == "update_channel" }.count == 1)
        if geteuid() != 0 {
            NativePreferences.shared.set("beta", true, writable: true)
            try await Task.sleep(nanoseconds: 100_000_000)
            precondition(bridgeEvents().filter { $0 == "update_channel" }.count == 2)
        }
        store.send("uninstall", [:])
        precondition(!store.controlsEnabled && store.uninstallStarted)
        store.send("set_switch", ["which": "limiter", "on": true])
        try await Task.sleep(nanoseconds: 100_000_000)
        precondition(store.uninstallResult == "Fixture removal failed.")
        let stoppedCount = bridgeEvents().count
        store.selectedKey = "C"
        try await Task.sleep(nanoseconds: 600_000_000)
        precondition(bridgeEvents().count == stoppedCount)
        await withCheckedContinuation { continuation in store.close { continuation.resume() } }
        precondition(Array(bridgeEvents().suffix(3)) == ["begin", "drain", "close"])
        fakeWritable = false
        let watcher = NativeStore(preview: false, admin: false)
        try await Task.sleep(nanoseconds: 100_000_000)
        watcher.send("doctor_run")
        watcher.send("reset_totals")
        try await Task.sleep(nanoseconds: 100_000_000)
        precondition(bridgeEvents().contains("doctor_run") && !bridgeEvents().contains("reset_totals"))
        await withCheckedContinuation { continuation in watcher.close { continuation.resume() } }
        precondition(Array(bridgeEvents().suffix(2)) == ["begin", "close"])
        let preview = NativeStore(preview: true, admin: true)
        try await Task.sleep(nanoseconds: 100_000_000)
        let doctorCount = bridgeEvents().filter { $0 == "doctor_run" }.count
        preview.send("doctor_run")
        try await Task.sleep(nanoseconds: 100_000_000)
        precondition(!preview.canRunDoctor && bridgeEvents().filter { $0 == "doctor_run" }.count == doctorCount)
        await withCheckedContinuation { continuation in preview.close { continuation.resume() } }
        print("Store fixtures passed: beta dedup/change, selection invalidation, uninstall failure freeze, read-only/preview authorization, begin-drain-close")
        #endif
        print("Host fixtures passed: rule schema, integer bounds, UTF-8, optional services/peers, selection redaction, uninstall replies, saved views")
    }
}

#if NATIVE_HOST_STORE_TEST
// Compile only with this fixture, never link these fake C entry points into the application.
private let eventLock = NSLock()
private var events: [String] = []
private var fakeSnapshot = ""
private var fakeWritable = true
private func record(_ event: String) { eventLock.lock(); events.append(event); eventLock.unlock() }
private func bridgeEvents() -> [String] { eventLock.lock(); defer { eventLock.unlock() }; return events }
let shim = 0
func isAdmin() -> Bool { false }
final class Extension {
    static let shared = Extension()
    func waitForStop() { record("drain") }
}
func nw_native_open(_ shim: Int, _ preview: Int, _ admin: Int) -> UnsafeMutableRawPointer? {
    UnsafeMutableRawPointer(bitPattern: 1)
}
func nw_native_writable(_ session: UnsafeMutableRawPointer) -> Int { fakeWritable ? 1 : 0 }
func nw_native_snapshot(_ session: UnsafeMutableRawPointer, _ selected: UnsafePointer<CChar>?) -> UnsafeMutablePointer<CChar>? {
    record("snapshot")
    let json = fakeWritable ? fakeSnapshot : fakeSnapshot.replacingOccurrences(of: "\"writable\":true", with: "\"writable\":false")
    return strdup(json)
}
func nw_native_action(_ session: UnsafeMutableRawPointer, _ request: UnsafePointer<CChar>) -> UnsafeMutablePointer<CChar>? {
    let object = try! JSONSerialization.jsonObject(with: Data(String(cString: request).utf8)) as! [String: Any]
    let action = object["action"] as! String
    record(action)
    return strdup(action == "uninstall" ? #"{"ok":false,"error":"Fixture removal failed."}"# : #"{"ok":true}"#)
}
func nw_native_begin_shutdown(_ session: UnsafeMutableRawPointer) { record("begin") }
func nw_native_close(_ session: UnsafeMutableRawPointer) { record("close") }
func nw_native_free(_ pointer: UnsafeMutablePointer<CChar>) { free(pointer) }
func nw_native_parse_limit(_ text: UnsafePointer<CChar>?, _ unit: UnsafePointer<CChar>?) -> UInt32 { 0 }
#endif
