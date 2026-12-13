import XCTest
@testable import NetWardenPrototype

final class TelemetryTests: XCTestCase {
    private let fixture = #"{"version":1,"total_down":1200.5,"total_up":40,"monitor_error":null,"rules_error":null,"blocker_on":true,"limiter_on":false,"apps":[{"key":"app:1","name":"Example","path":"/Applications/Example.app","down":1200.5,"up":40,"connections":2}],"rules":[{"id":42,"type":"limit","applies_to":"app","app_name":"Example","path":"/Applications/Example.app","bytes_per_sec":1024,"priority":null,"enabled":true,"weight":1}]}"#

    func testValidV1Fixture() throws {
        let snapshot = try FeedSnapshot.decode(Data(fixture.utf8))
        XCTAssertEqual(snapshot.version, 1)
        XCTAssertEqual(snapshot.apps.first?.id, "app:1")
        XCTAssertEqual(snapshot.apps.first?.connections, 2)
        XCTAssertEqual(snapshot.rules.first?.bytes_per_sec, 1024)
        XCTAssertNil(snapshot.monitor_error)
    }

    func testMalformedAndUnsupported() {
        XCTAssertThrowsError(try FeedSnapshot.decode(Data("{}".utf8)))
        XCTAssertThrowsError(try FeedSnapshot.decode(Data("not JSON".utf8)))
        XCTAssertThrowsError(try FeedSnapshot.decode(Data(fixture.replacingOccurrences(of: "\"version\":1", with: "\"version\":2").utf8))) { error in
            guard case FeedError.unsupportedVersion(2) = error else { return XCTFail("Expected unsupported version") }
        }
    }

    func testFramingAtEveryChunkBoundary() throws {
        let first = Data(fixture.utf8)
        let bytes = first + Data("\n".utf8) + first + Data("\n".utf8)
        for boundary in 0...bytes.count {
            var framer = NDJSONFramer()
            let lines = try framer.append(Data(bytes.prefix(boundary))) + framer.append(Data(bytes.dropFirst(boundary)))
            XCTAssertEqual(lines, [first, first])
            XCTAssertNoThrow(try framer.finish())
        }
    }

    func testShortFrameArrivesBeforePipeWriterCloses() throws {
        let pipe = Pipe()
        defer { try? pipe.fileHandleForWriting.close() }
        let frame = Data(fixture.utf8)
        let received = expectation(description: "Short frame received while writer is open")
        let finished = expectation(description: "EOF after writer closes")
        DispatchQueue.global(qos: .utility).async {
            defer {
                try? pipe.fileHandleForReading.close()
                finished.fulfill()
            }
            do {
                var buffer = [UInt8](repeating: 0, count: 64 * 1024)
                var framer = NDJSONFramer()
                let chunk = try XCTUnwrap(readFeedChunk(from: pipe.fileHandleForReading.fileDescriptor, into: &buffer))
                let lines = try framer.append(chunk)
                XCTAssertEqual(lines, [frame])
                XCTAssertEqual(try FeedSnapshot.decode(XCTUnwrap(lines.first)).version, 1)
                received.fulfill()
                XCTAssertNil(try readFeedChunk(from: pipe.fileHandleForReading.fileDescriptor, into: &buffer))
                XCTAssertNoThrow(try framer.finish())
            } catch { XCTFail("Pipe read failed: \(error)") }
        }
        try pipe.fileHandleForWriting.write(contentsOf: frame + Data("\n".utf8))
        wait(for: [received], timeout: 2)
        try pipe.fileHandleForWriting.close()
        wait(for: [finished], timeout: 2)
    }

    func testPipeReadErrorIsNotEOF() {
        var buffer = [UInt8](repeating: 0, count: 64 * 1024)
        XCTAssertThrowsError(try readFeedChunk(from: -1, into: &buffer)) { error in
            XCTAssertEqual((error as? POSIXError)?.code, .EBADF)
        }
    }

    func testFramingLimitAndTruncatedEOF() throws {
        var framer = NDJSONFramer()
        XCTAssertEqual(try framer.append(Data("partial".utf8)), [])
        XCTAssertThrowsError(try framer.finish())
        XCTAssertThrowsError(try framer.append(Data(repeating: 65, count: NDJSONFramer.maximumFrameBytes)))
    }

    func testRejectsDuplicateRowIDs() {
        let duplicate = fixture.replacingOccurrences(of: "\"rules\":[", with: "\"rules\":[{\"id\":42,\"type\":\"block\",\"applies_to\":\"app\",\"app_name\":\"Example\",\"path\":\"\",\"bytes_per_sec\":null,\"priority\":null,\"enabled\":false,\"weight\":0},")
        XCTAssertThrowsError(try FeedSnapshot.decode(Data(duplicate.utf8)))
    }

    func testCancelledSessionDoesNotLaunch() async throws {
        let session = FeedSession()
        session.stop()
        var received = 0
        for try await _ in session.snapshots() { received += 1 }
        XCTAssertEqual(received, 0)
    }

    func testInvalidRateIsNotZero() {
        XCTAssertNil(validRate(-1))
        XCTAssertNil(validRate(.infinity))
        XCTAssertNil(validRate(.nan))
        XCTAssertEqual(validRate(0), 0)
        XCTAssertEqual(rateText(nil), "Unavailable")
    }

    @MainActor
    func testDisconnectAndMonitorErrorsFreezeLastGoodTraffic() throws {
        let telemetry = Telemetry()
        let now = Date()
        let good = try FeedSnapshot.decode(Data(fixture.utf8))
        telemetry.accept(good, now: now)
        XCTAssertEqual(telemetry.state(at: now), "Live")
        XCTAssertEqual(telemetry.state(at: now.addingTimeInterval(4)), "Stale")
        let bad = try FeedSnapshot.decode(Data(fixture.replacingOccurrences(of: "\"monitor_error\":null", with: "\"monitor_error\":\"offline\"").utf8))
        telemetry.accept(bad, now: now.addingTimeInterval(5))
        XCTAssertEqual(telemetry.history.count, 1)
        XCTAssertEqual(telemetry.goodAt, now)
        XCTAssertEqual(telemetry.activity?.total_down, good.total_down)
        XCTAssertEqual(telemetry.state(at: now.addingTimeInterval(5)), "Stale")
    }

    @MainActor
    func testHistoryRemainsBounded() throws {
        let telemetry = Telemetry()
        let snapshot = try FeedSnapshot.decode(Data(fixture.utf8))
        let start = Date()
        for second in 0...120 { telemetry.accept(snapshot, now: start.addingTimeInterval(Double(second))) }
        XCTAssertEqual(telemetry.history.count, 61)
        XCTAssertEqual(telemetry.history.first?.time, start.addingTimeInterval(60))
    }
}
