import Foundation

struct NativeSnapshot: Decodable {
    let version: Int
    let writable: Bool
    let notice: String?
    let error: String?
    let config_dir: String
    let host: String
    let totals_measured: Bool
    let total_down: Double
    let total_up: Double
    let internet_down: Double
    let internet_up: Double
    let local_down: Double
    let local_up: Double
    let session_in: UInt64
    let session_out: UInt64
    let blocker_on: Bool
    let limiter_on: Bool
    let priority_on: Bool?
    let quota_on: Bool?
    let quotas: [String: UInt64]?
    let priority: NativePrioritySettings

    var priorityOn: Bool { priority_on ?? true }
    var quotaOn: Bool { quota_on ?? false }
    var activeQuotas: [String: UInt64] { quotas ?? [:] }
    let status: NativeStatus
    let apps: [NativeAppRow]
    let rules: [NativeRule]
    let interfaces: [NativeInterface]
    var history: [[Double]]
    var connections: [NativeConnection]
    let services: NativeServicesSnapshot?
    let peers: [NativePeer]?

    mutating func clearSelectionDetails() {
        history = []
        connections = []
    }
}

struct NativeActionReply: Decodable {
    let ok: Bool
    let error: String?
    let message: String?
}

struct NativeStatus: Decodable {
    let platform: String?
    let monitor: NativeFeature
    let firewall: NativeFeature
    let limiter: NativeFeature
    let limiter_hint: String?
}

struct NativeFeature: Decodable {
    let state: String
    let reason: String?
}

struct NativeAppRow: Decodable, Identifiable {
    var id: String { key }
    let key: String
    let name: String
    let path: String
    let active: Bool
    let running: Bool
    let down: Double
    let up: Double
    let total_in: UInt64
    let total_out: UInt64
    let connections: UInt
    let priority: String?
    let limit_in: UInt32?
    let limit_out: UInt32?
    let firewall_in: String?
    let firewall_out: String?
    let rule_status_count: Int?
    let cap_in: UInt32?
    let cap_out: UInt32?

    var ruleStatusCount: Int { rule_status_count ?? 0 }
    var onlineRank: Int { active ? 1 : 0 }
    var totalRate: Double { down + up }
}

enum NativeDir: String, Codable, CaseIterable {
    case `in` = "In", out = "Out", both = "Both"
}

enum NativeFwAction: String, Codable, CaseIterable {
    case allow = "Allow", deny = "Deny"
}

enum NativePriority: String, Codable, CaseIterable {
    case low = "Low", normal = "Normal", high = "High", critical = "Critical"
}

enum NativeCapacityMode: String, Codable, CaseIterable {
    case manual = "Manual", peak = "Peak", delay = "Delay"
}

struct NativePrioritySettings: Codable, Equatable {
    var mode: NativeCapacityMode
    var down: UInt32
    var up: UInt32
}

enum NativeRuleKind: Codable, Equatable {
    case limit(bytes_per_sec: UInt32)
    case firewall(action: NativeFwAction)
    case priority(level: NativePriority)

    private enum Tag: String, CodingKey { case limit = "Limit", firewall = "Firewall", priority = "Priority" }
    private enum Field: String, CodingKey { case bytes_per_sec, action, level }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: Tag.self)
        guard container.allKeys.count == 1, let tag = container.allKeys.first else {
            throw DecodingError.dataCorrupted(.init(codingPath: decoder.codingPath, debugDescription: "Expected one rule kind"))
        }
        let fields = try container.nestedContainer(keyedBy: Field.self, forKey: tag)
        switch tag {
        case .limit: self = .limit(bytes_per_sec: try fields.decode(UInt32.self, forKey: .bytes_per_sec))
        case .firewall: self = .firewall(action: try fields.decode(NativeFwAction.self, forKey: .action))
        case .priority: self = .priority(level: try fields.decode(NativePriority.self, forKey: .level))
        }
    }

    func encode(to encoder: Encoder) throws {
        var container = encoder.container(keyedBy: Tag.self)
        switch self {
        case .limit(let value):
            var fields = container.nestedContainer(keyedBy: Field.self, forKey: .limit)
            try fields.encode(value, forKey: .bytes_per_sec)
        case .firewall(let action):
            var fields = container.nestedContainer(keyedBy: Field.self, forKey: .firewall)
            try fields.encode(action, forKey: .action)
        case .priority(let level):
            var fields = container.nestedContainer(keyedBy: Field.self, forKey: .priority)
            try fields.encode(level, forKey: .level)
        }
    }
}

struct NativeRule: Codable, Identifiable {
    let id: UInt64
    let app_path: String
    let app_name: String
    let dir: NativeDir
    let kind: NativeRuleKind
    let enabled: Bool
    let weight: Int32
    let created_unix: UInt64
}

struct NativeConnection: Decodable {
    let pid: UInt32
    let proto: String
    let local: String
    let remote: String?
    let state: String
}

struct NativePeer: Decodable {
    let address: String
    let local: Bool
    let connections: UInt
}

struct NativeInterface: Decodable {
    let name: String
    let description: String
    let active: Bool
}

enum NativeSection: String, CaseIterable, Identifiable {
    case activity, rules, filters, networks, quotas, status
    var id: String { rawValue }
    var title: String { rawValue.capitalized }

    var systemImage: String {
        switch self {
        case .activity: return "waveform.path.ecg"
        case .rules: return "slider.horizontal.3"
        case .filters: return "line.3.horizontal.decrease.circle"
        case .networks: return "network"
        case .quotas: return "chart.pie"
        case .status: return "stethoscope"
        }
    }

    static let monitorSections: [NativeSection] = [.activity, .networks, .quotas]
    static let controlSections: [NativeSection] = [.rules]
    static let systemSections: [NativeSection] = [.status]
}
