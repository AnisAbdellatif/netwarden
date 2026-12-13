import Foundation
import Combine
import Darwin

struct FeedSnapshot: Decodable {
    let version: Int
    let total_down: Double
    let total_up: Double
    let monitor_error: String?
    let rules_error: String?
    let blocker_on: Bool
    let limiter_on: Bool
    let apps: [AppTraffic]
    let rules: [ConfiguredRule]

    static func decode(_ data: Data) throws -> Self {
        let snapshot = try JSONDecoder().decode(Self.self, from: data)
        guard snapshot.version == 1 else { throw FeedError.unsupportedVersion(snapshot.version) }
        guard Set(snapshot.apps.map(\.key)).count == snapshot.apps.count,
              Set(snapshot.rules.map(\.id)).count == snapshot.rules.count else {
            throw FeedError.malformed
        }
        return snapshot
    }
}

struct AppTraffic: Decodable, Identifiable {
    let key: String
    let name: String
    let path: String
    let down: Double
    let up: Double
    let connections: UInt
    var id: String { key }
}

struct ConfiguredRule: Decodable, Identifiable {
    let id: UInt64
    let type: String
    let applies_to: String
    let app_name: String
    let path: String
    let bytes_per_sec: UInt32?
    let priority: String?
    let enabled: Bool
    let weight: Int
}

enum FeedError: LocalizedError {
    case unsupportedVersion(Int), malformed, oversized, truncated, launch, disconnected, exited(Int32)
    var errorDescription: String? {
        switch self {
        case .unsupportedVersion(let version): return "Unsupported feed version \(version). Rebuild this prototype and its bundled helper together."
        case .malformed: return "The helper sent malformed telemetry. Rebuild the prototype before reopening it."
        case .oversized: return "The helper exceeded the 4 MiB frame limit. Close and rebuild the prototype."
        case .truncated: return "The helper disconnected during a telemetry frame. Reopen the prototype to reconnect."
        case .launch: return "The bundled feed helper could not launch. Run SwiftUIPrototype/build.sh, then open the generated app."
        case .disconnected: return "The feed helper closed its output. Reopen the prototype to reconnect; rebuild it if this continues."
        case .exited(let status): return "The feed helper exited with status \(status). Reopen the prototype; rebuild it if this continues."
        }
    }
}

struct NDJSONFramer {
    static let maximumFrameBytes = 4 * 1024 * 1024
    private var buffer = Data()

    mutating func append(_ chunk: Data) throws -> [Data] {
        var lines: [Data] = []
        var start = chunk.startIndex
        for index in chunk.indices where chunk[index] == 10 {
            guard buffer.count + chunk.distance(from: start, to: index) <= Self.maximumFrameBytes else {
                throw FeedError.oversized
            }
            buffer.append(chunk[start..<index])
            lines.append(buffer)
            buffer = Data()
            start = chunk.index(after: index)
        }
        guard buffer.count + chunk.distance(from: start, to: chunk.endIndex) <= Self.maximumFrameBytes else {
            throw FeedError.oversized
        }
        buffer.append(chunk[start...])
        return lines
    }

    func finish() throws {
        guard buffer.isEmpty else { throw FeedError.truncated }
    }
}

func readFeedChunk(from descriptor: Int32, into buffer: inout [UInt8]) throws -> Data? {
    while true {
        // Foundation's read(upToCount:) can wait for a full buffer on a live pipe.
        let count = buffer.withUnsafeMutableBytes { Darwin.read(descriptor, $0.baseAddress, $0.count) }
        if count > 0 { return Data(buffer.prefix(count)) }
        if count == 0 { return nil }
        if errno != EINTR { throw POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO) }
    }
}

// Owns the child until waitUntilExit reaps it, including cancellation during launch.
final class FeedSession: @unchecked Sendable {
    private let lock = NSLock()
    private var process: Process?
    private var cancelled = false

    func stop() {
        lock.lock()
        cancelled = true
        let child = process
        if let child, child.isRunning { child.terminate() }
        lock.unlock()
        if let child {
            DispatchQueue.global().asyncAfter(deadline: .now() + 2) {
                self.lock.lock()
                defer { self.lock.unlock() }
                if child.isRunning { kill(child.processIdentifier, SIGKILL) }
            }
        }
    }

    func snapshots() -> AsyncThrowingStream<FeedSnapshot, Error> {
        AsyncThrowingStream(bufferingPolicy: .bufferingNewest(1)) { continuation in
            continuation.onTermination = { _ in self.stop() }
            DispatchQueue.global(qos: .utility).async {
                let child = Process()
                let output = Pipe()
                child.executableURL = Bundle.main.bundleURL.appendingPathComponent("Contents/MacOS/netwarden-swiftui-feed")
                child.standardOutput = output
                child.standardError = FileHandle.nullDevice
                child.standardInput = FileHandle.nullDevice
                self.lock.lock()
                if self.cancelled {
                    self.lock.unlock()
                    continuation.finish()
                    return
                }
                self.process = child
                do { try child.run() } catch {
                    self.process = nil
                    self.lock.unlock()
                    continuation.finish(throwing: FeedError.launch)
                    return
                }
                self.lock.unlock()
                var failure: Error?
                do {
                    var framer = NDJSONFramer()
                    var buffer = [UInt8](repeating: 0, count: 64 * 1024)
                    while let chunk = try readFeedChunk(from: output.fileHandleForReading.fileDescriptor, into: &buffer) {
                        for line in try framer.append(chunk) {
                            do { continuation.yield(try FeedSnapshot.decode(line)) }
                            catch let error as FeedError { throw error }
                            catch { throw FeedError.malformed }
                        }
                    }
                    try framer.finish()
                } catch { failure = error is FeedError ? error : FeedError.malformed; self.stop() }
                self.lock.lock()
                let wasCancelled = self.cancelled
                self.lock.unlock()
                if !wasCancelled && child.isRunning {
                    failure = failure ?? FeedError.disconnected
                    self.stop()
                }
                child.waitUntilExit()
                try? output.fileHandleForReading.close()
                self.lock.lock()
                self.process = nil
                let cancelled = self.cancelled
                self.lock.unlock()
                if let failure { continuation.finish(throwing: failure) }
                else if !cancelled { continuation.finish(throwing: FeedError.exited(child.terminationStatus)) }
                else { continuation.finish() }
            }
        }
    }
}

struct TrafficSample: Identifiable {
    let time: Date
    let down: Double?
    let up: Double?
    var id: Date { time }
}

func validRate(_ value: Double) -> Double? { value.isFinite && value >= 0 ? value : nil }

func rateText(_ value: Double?) -> String {
    guard let value, let valid = validRate(value) else { return "Unavailable" }
    let units = ["B/s", "KB/s", "MB/s", "GB/s", "TB/s"]
    var amount = valid
    var unit = 0
    while amount >= 1_000 && unit < units.count - 1 { amount /= 1_000; unit += 1 }
    return amount.formatted(.number.precision(.fractionLength(0...1))) + " " + units[unit]
}

@MainActor
final class Telemetry: ObservableObject {
    @Published private(set) var snapshot: FeedSnapshot?
    @Published private(set) var activity: FeedSnapshot?
    @Published private(set) var history: [TrafficSample] = []
    @Published private(set) var receivedAt: Date?
    @Published private(set) var goodAt: Date?
    @Published private(set) var failure: String?
    private var started = false
    private var session: FeedSession?

    func stop() { session?.stop() }

    func run() async {
        guard !started else { return }
        started = true
        let session = FeedSession()
        self.session = session
        await withTaskCancellationHandler {
            do {
                for try await value in session.snapshots() {
                    guard !Task.isCancelled else { break }
                    accept(value)
                }
            } catch {
                if !Task.isCancelled { failure = error.localizedDescription }
            }
            session.stop()
        } onCancel: { session.stop() }
    }

    func accept(_ value: FeedSnapshot, now: Date = Date()) {
        snapshot = value
        receivedAt = now
        guard value.monitor_error == nil else { return }
        activity = value
        goodAt = now
        history.removeAll { $0.time < now.addingTimeInterval(-60) }
        history.append(TrafficSample(time: now, down: validRate(value.total_down), up: validRate(value.total_up)))
        // Bound memory even if a broken helper floods several thousand samples per second.
        if history.count > 600 { history.removeFirst(history.count - 600) }
    }

    func state(at now: Date) -> String {
        if failure != nil { return activity == nil ? "Unavailable" : "Stale" }
        if snapshot?.monitor_error != nil { return activity == nil ? "Unavailable" : "Stale" }
        guard let receivedAt else { return "Waiting" }
        return now.timeIntervalSince(receivedAt) > 3 ? "Stale" : "Live"
    }

    func warning(at now: Date) -> String? {
        if let failure { return failure }
        if snapshot?.monitor_error != nil { return "The network monitor is unavailable. Check NetWarden’s network monitor, then reopen this prototype. Last good traffic remains frozen." }
        if let receivedAt, now.timeIntervalSince(receivedAt) > 3 { return "No telemetry for more than 3 seconds. Last good traffic remains frozen. Reopen the prototype to reconnect." }
        return nil
    }
}
