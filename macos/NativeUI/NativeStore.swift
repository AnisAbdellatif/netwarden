#if NETWARDEN_SWIFTUI
import Foundation
import Combine

@MainActor
final class NativeStore: ObservableObject {
    @Published private(set) var snapshot: NativeSnapshot?
    @Published var selectedKey: String? {
        didSet {
            guard selectedKey != oldValue else { return }
            selectionGeneration &+= 1
            snapshot?.clearSelectionDetails()
            worker.select(selectedKey, generation: selectionGeneration)
        }
    }
    @Published var actionError: String?
    @Published private(set) var uninstallStarted = false
    @Published private(set) var uninstallResult: String?
    @Published private(set) var closing = false
    var controlsEnabled: Bool { !closing && !uninstallStarted }
    var canRunDoctor: Bool { controlsEnabled && !preview }
    private let worker = NativeWorker()
    private let preview: Bool
    private var selectionGeneration: UInt64 = 0
    private var preferenceChanges: AnyCancellable?
    private var sentChannel: (directory: String, beta: Bool)?

    init(preview: Bool = CommandLine.arguments.contains("--native-preview"), admin: Bool = isAdmin()) {
        self.preview = preview
        worker.publish = { [weak self] generation, result in
            DispatchQueue.main.async {
                guard let self, self.controlsEnabled else { return }
                switch result {
                case .success(var snapshot):
                    if generation != self.selectionGeneration { snapshot.clearSelectionDetails() }
                    self.snapshot = snapshot
                    NativePreferences.shared.load(directory: snapshot.config_dir)
                    self.syncUpdateChannel()
                case .failure(let error): self.actionError = error.localizedDescription
                }
            }
        }
        preferenceChanges = NativePreferences.shared.$values.map(\.beta).removeDuplicates().sink { [weak self] _ in
            // Published values arrive before the save assigns its final values/error.
            DispatchQueue.main.async { self?.syncUpdateChannel() }
        }
        worker.start(preview: preview, admin: admin)
    }

    private func syncUpdateChannel() {
        guard controlsEnabled, let snapshot, snapshot.writable, NativePreferences.shared.error == nil else { return }
        let beta = NativePreferences.shared.values.beta
        guard sentChannel?.directory != snapshot.config_dir || sentChannel?.beta != beta else { return }
        sentChannel = (snapshot.config_dir, beta)
        send("update_channel", ["beta": beta])
    }

    func send(_ action: String, _ fields: [String: Any] = [:]) {
        guard controlsEnabled else { return }
        guard snapshot?.writable == true || (action == "doctor_run" && !preview) else {
            actionError = "This session is read-only."
            return
        }
        var request = fields
        request["action"] = action
        guard JSONSerialization.isValidJSONObject(request) else {
            actionError = "The command is not valid JSON."
            return
        }
        do {
            let data = try JSONSerialization.data(withJSONObject: request)
            guard let text = String(data: data, encoding: .utf8) else {
                throw NativeBridgeError.message("The command is not UTF-8.")
            }
            let uninstall = action == "uninstall"
            if uninstall { uninstallStarted = true; actionError = nil }
            worker.send(text, uninstall: uninstall) { [weak self] result in
                DispatchQueue.main.async {
                    guard let self, !self.closing else { return }
                    switch result {
                    case .success(let reply):
                        if uninstall {
                            var message = reply.message ?? reply.error ?? (reply.ok ? "NetWarden was removed." : "Uninstall failed.")
                            if !reply.ok, let error = reply.error, error != message { message += "\n" + error }
                            self.uninstallResult = message
                        } else { self.actionError = reply.ok ? nil : (reply.error ?? "The command failed.") }
                    case .failure(let error):
                        if uninstall { self.uninstallResult = error.localizedDescription }
                        else { self.actionError = error.localizedDescription }
                    }
                }
            }
        } catch { actionError = error.localizedDescription }
    }

    func close(_ completion: @escaping () -> Void) {
        guard !closing else { return }
        closing = true
        worker.beginShutdown { [self] owner in
            DispatchQueue.main.async {
                if owner { Extension.shared.waitForStop() }
                self.worker.finishClose {
                    DispatchQueue.main.async(execute: completion)
                }
            }
        }
    }
}

private enum NativeBridgeError: LocalizedError {
    case message(String)
    var errorDescription: String? {
        switch self { case .message(let text): return text }
    }
}

// The session, timer and all C calls belong exclusively to this serial utility queue.
private final class NativeWorker {
    let queue = DispatchQueue(label: "me.anisabdellatif.netwarden.native", qos: .utility)
    var publish: ((UInt64, Result<NativeSnapshot, Error>) -> Void)?
    private var session: UnsafeMutableRawPointer?
    private var timer: DispatchSourceTimer?
    private var selectedKey: String?
    private var selectionGeneration: UInt64 = 0
    private var owner = false
    private var stopped = false
    private var shutdownBegan = false

    func start(preview: Bool, admin: Bool) {
        queue.async { [self] in
            guard !self.stopped else { return }
            self.session = nw_native_open(shim, preview ? 1 : 0, admin ? 1 : 0)
            guard let session = self.session else {
                self.publish?(self.selectionGeneration, .failure(NativeBridgeError.message("Could not open the native engine.")))
                return
            }
            self.owner = !preview && nw_native_writable(session) != 0
            self.refresh()
            let timer = DispatchSource.makeTimerSource(queue: self.queue)
            timer.schedule(deadline: .now() + .milliseconds(1000), repeating: .milliseconds(1000), leeway: .milliseconds(150))
            timer.setEventHandler { [weak self] in self?.refresh() }
            self.timer = timer
            timer.resume()
        }
    }

    func select(_ key: String?, generation: UInt64) {
        queue.async {
            guard !self.stopped else { return }
            self.selectedKey = key
            self.selectionGeneration = generation
            self.refresh()
        }
    }

    private func decode<T: Decodable>(_ pointer: UnsafeMutablePointer<CChar>?, as type: T.Type) throws -> T {
        guard let pointer else { throw NativeBridgeError.message("The native engine returned no result.") }
        defer { nw_native_free(pointer) }
        guard let text = String(validatingUTF8: pointer) else {
            throw NativeBridgeError.message("The native engine returned invalid UTF-8.")
        }
        return try JSONDecoder().decode(type, from: Data(text.utf8))
    }

    private func refresh() {
        guard !stopped, let session else { return }
        let key = selectedKey
        let generation = selectionGeneration
        let result = Result { () throws -> NativeSnapshot in
            let pointer = key.map { value in value.withCString { nw_native_snapshot(session, $0) } }
                ?? nw_native_snapshot(session, nil)
            let snapshot = try decode(pointer, as: NativeSnapshot.self)
            guard snapshot.version == 1 else {
                throw NativeBridgeError.message("Unsupported native snapshot version: \(snapshot.version).")
            }
            return snapshot
        }
        publish?(generation, result)
    }

    func send(_ text: String, uninstall: Bool, completion: @escaping (Result<NativeActionReply, Error>) -> Void) {
        queue.async {
            guard !self.stopped, let session = self.session else {
                completion(.failure(NativeBridgeError.message("The native engine is closed.")))
                return
            }
            if uninstall { self.stopPolling() }
            completion(Result { try self.decode(text.withCString { nw_native_action(session, $0) }, as: NativeActionReply.self) })
            if !uninstall { self.refresh() }
        }
    }

    private func stopPolling() {
        stopped = true
        timer?.cancel()
        timer = nil
    }

    func beginShutdown(_ completion: @escaping (Bool) -> Void) {
        queue.async {
            self.stopPolling()
            if !self.shutdownBegan {
                self.shutdownBegan = true
                if let session = self.session { nw_native_begin_shutdown(session) }
            }
            completion(self.owner)
        }
    }

    func finishClose(_ completion: @escaping () -> Void) {
        queue.async {
            if let session = self.session { nw_native_close(session) }
            self.session = nil
            completion()
        }
    }
}
#endif
