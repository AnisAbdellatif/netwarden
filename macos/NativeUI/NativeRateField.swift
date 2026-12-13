import SwiftUI

enum NativeRateUnit: String, CaseIterable, Identifiable {
    case B, KB, MB, GB, b, Kb, Mb, Gb
    var id: String { rawValue }
    var label: String { rawValue + "/s" }

    var bytes: Double {
        let k = 1024.0
        switch self {
        case .B: return 1.0
        case .KB: return k
        case .MB: return k * k
        case .GB: return k * k * k
        case .b: return 1.0 / 8.0
        case .Kb: return k / 8.0
        case .Mb: return k * k / 8.0
        case .Gb: return k * k * k / 8.0
        }
    }

    static func auto(bytes: Double, bits: Bool) -> NativeRateUnit {
        let family: [NativeRateUnit] = bits ? [.b, .Kb, .Mb, .Gb] : [.B, .KB, .MB, .GB]
        var chosen = family[0]
        for unit in family where abs(bytes) >= unit.bytes { chosen = unit }
        return chosen
    }
}

func nativeParseLimit(_ text: String, unit: NativeRateUnit) -> UInt32? {
    #if NETWARDEN_SWIFTUI
    let parsed = nw_native_parse_limit(text, unit.rawValue)
    return parsed > 0 ? parsed : nil
    #else
    return nil
    #endif
}

func nativeInitialRate(_ bytesPerSec: UInt32, bits: Bool) -> (text: String, unit: NativeRateUnit) {
    let unit = NativeRateUnit.auto(bytes: Double(bytesPerSec), bits: bits)
    let value = Double(bytesPerSec) / unit.bytes
    let rounded = (value * 10_000.0).rounded() / 10_000.0
    var text = String(format: "%.4f", rounded)
    while text.contains(".") && (text.hasSuffix("0") || text.hasSuffix(".")) {
        text.removeLast()
    }
    // Fall back to exact B/s whenever the rounded auto unit would lose precision or overflow.
    if let parsed = nativeParseLimit(text, unit: unit), parsed == bytesPerSec {
        return (text, unit)
    }
    return (String(bytesPerSec), .B)
}

struct NativeRateField: View {
    static let presets: [(label: String, bytesPerSec: UInt32)] = [
        ("64 KB/s", 64 * 1024),
        ("256 KB/s", 256 * 1024),
        ("1 MB/s", 1024 * 1024),
        ("5 MB/s", 5 * 1024 * 1024),
    ]

    @Binding var text: String
    @Binding var unit: NativeRateUnit
    var bits: Bool

    var parsedBytesPerSec: UInt32? { nativeParseLimit(text, unit: unit) }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 8) {
                TextField("Rate", text: $text)
                    .textFieldStyle(.roundedBorder)
                    .accessibilityLabel("Speed limit value")
                Picker("Unit", selection: $unit) {
                    ForEach(NativeRateUnit.allCases) { item in
                        Text(item.label).tag(item)
                    }
                }
                .labelsHidden()
                .frame(width: 96)
                .accessibilityLabel("Speed limit unit")
            }
            HStack(spacing: 6) {
                ForEach(Self.presets, id: \.bytesPerSec) { preset in
                    Button(preset.label) {
                        let initial = nativeInitialRate(preset.bytesPerSec, bits: bits)
                        text = initial.text
                        unit = initial.unit
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.small)
                }
            }
            if !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && parsedBytesPerSec == nil {
                Text("Enter a positive rate up to 4294967295 B/s.")
                    .font(.caption)
                    .foregroundStyle(.red)
            } else {
                Text("Allowed range: 1 B/s to 4294967295 B/s (1024 base).")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
        }
    }
}
