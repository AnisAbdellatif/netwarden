import SwiftUI
import AppKit

@main
struct NetWardenApp: App {
    var body: some Scene {
        WindowGroup("NetWarden Prototype") {
            Dashboard()
        }
        .defaultSize(width: 1080, height: 700)
        .windowResizability(.contentMinSize)
    }
}

// Observe the actual owning window; SwiftUI disappearance alone need not mean close.
struct WindowLifecycle: NSViewRepresentable {
    let onClose: () -> Void

    func makeNSView(context: Context) -> CloseObserverView {
        CloseObserverView(onClose: onClose)
    }
    func updateNSView(_ nsView: CloseObserverView, context: Context) {}

    final class CloseObserverView: NSView {
        let onClose: () -> Void
        private var observer: NSObjectProtocol?
        init(onClose: @escaping () -> Void) {
            self.onClose = onClose
            super.init(frame: .zero)
        }
        required init?(coder: NSCoder) { fatalError("Not loaded from a storyboard") }
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            if let observer { NotificationCenter.default.removeObserver(observer) }
            guard let window else { observer = nil; return }
            observer = NotificationCenter.default.addObserver(forName: NSWindow.willCloseNotification, object: window, queue: .main) { [onClose] _ in onClose() }
        }
        deinit {
            if let observer { NotificationCenter.default.removeObserver(observer) }
        }
    }
}
