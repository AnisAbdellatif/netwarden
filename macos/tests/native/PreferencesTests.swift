import Foundation

@main struct PreferencesTests {
    @MainActor static func main() throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("netwarden-preferences-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: false)
        defer { try? FileManager.default.removeItem(at: directory) }
        let file = directory.appendingPathComponent("ui.json")
        func expectData(_ expected: Data) throws {
            let actual = try Data(contentsOf: file)
            precondition(actual == expected)
        }
        let old = Data(#"{"zoom":1.25,"bits":true,"with_chart":false,"rate_bits":false,"future":{"keep":7},"beta":true}"#.utf8)
        try old.write(to: file)
        let preferences = NativePreferences()
        preferences.load(directory: directory.path)
        precondition(preferences.values.zoom == 1.25 && preferences.values.bits && !preferences.values.with_chart)
        precondition(preferences.values.chart_buckets == 300 && preferences.values.chart_stream == "Both")
        preferences.set("more_columns", true, writable: false)
        try expectData(old)
        preferences.set("chart_buckets", 600, writable: true)
        preferences.set("chart_stream", "Download", writable: true)
        preferences.set("chart_shared_axis", true, writable: true)
        let object = try JSONSerialization.jsonObject(with: Data(contentsOf: file)) as! [String: Any]
        precondition((object["future"] as? [String: Int])?["keep"] == 7)
        precondition(object["rate_bits"] as? Bool == false && object["beta"] as? Bool == true)
        let reloaded = NativePreferences()
        reloaded.load(directory: directory.path)
        precondition(reloaded.values.chart_buckets == 600 && reloaded.values.chart_stream == "Download" && reloaded.values.chart_shared_axis)
        let beforeInvalid = try Data(contentsOf: file)
        preferences.set("chart_stream", "Bothish", writable: true)
        try expectData(beforeInvalid)
        for malformed in ["{broken", "[]", #"{"bits":"true"}"#, #"{"bits":null}"#, #"{"zoom":0}"#, #"{"chart_buckets":-1}"#] {
            let data = Data(malformed.utf8)
            try data.write(to: file)
            preferences.set("bits", false, writable: true)
            try expectData(data)
            precondition(preferences.error != nil)
        }
        try FileManager.default.removeItem(at: file)
        preferences.set("more_columns", true, writable: true)
        precondition(preferences.values.more_columns && preferences.error == nil, preferences.error ?? "more_columns not saved")
        let one = 1.0.formatted(.number.precision(.fractionLength(1)))
        precondition(nativeTrafficText(1024, bits: false, rate: true) == "\(one) KB/s")
        precondition(nativeTrafficText(128, bits: true) == "\(one) Kb")
        precondition(nativeTrafficText(.nan, bits: false) == "—")
        precondition(nativeTrafficText(-1, bits: false) == "—")
        print("Preferences fixtures passed: legacy defaults, read-only, unknown keys, canonical values, malformed protection, atomic create, units")
    }
}
