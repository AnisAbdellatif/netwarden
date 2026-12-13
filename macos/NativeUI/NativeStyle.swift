import SwiftUI
import AppKit

enum NativeTheme {
    static let download: Color = .blue
    static let upload: Color = .orange
}

@MainActor
enum NativeAppIconCache {
    private static var cache: [String: NSImage] = [:]

    static func icon(for path: String) -> NSImage {
        if let cached = cache[path] { return cached }
        let target: String
        if let range = path.range(of: ".app/Contents/MacOS/", options: .backwards) {
            target = String(path[..<range.lowerBound]) + ".app"
        } else if let range = path.range(of: ".appex/Contents/MacOS/", options: .backwards) {
            target = String(path[..<range.lowerBound]) + ".appex"
        } else {
            target = path
        }
        let image = NSWorkspace.shared.icon(forFile: target)
        cache[path] = image
        return image
    }
}

extension NativeSection {
    var accentColor: Color {
        switch self {
        case .activity: return .blue
        case .networks: return .teal
        case .filters: return .purple
        case .rules: return .orange
        case .quotas: return .pink
        case .status: return .green
        }
    }
}

struct NativeAmbientBackdrop: View {
    var accent: Color = .blue
    @Environment(\.colorScheme) private var colorScheme

    var body: some View {
        let strength = colorScheme == .dark ? 0.14 : 0.08
        ZStack {
            LinearGradient(
                colors: [
                    accent.opacity(strength),
                    Color.clear,
                    Color.indigo.opacity(strength * 0.65),
                ],
                startPoint: .topLeading,
                endPoint: .bottomTrailing
            )
            RadialGradient(
                colors: [accent.opacity(strength * 0.9), .clear],
                center: .topTrailing,
                startRadius: 20,
                endRadius: 520
            )
            RadialGradient(
                colors: [Color.cyan.opacity(strength * 0.55), .clear],
                center: .bottomLeading,
                startRadius: 20,
                endRadius: 480
            )
        }
        .ignoresSafeArea()
        .allowsHitTesting(false)
    }
}

struct NativeIconBadge: View {
    let systemImage: String
    let color: Color
    var size: CGFloat = 24

    var body: some View {
        ZStack {
            RoundedRectangle(cornerRadius: size * 0.28, style: .continuous)
                .fill(
                    LinearGradient(
                        colors: [color.opacity(0.95), color.opacity(0.72)],
                        startPoint: .topLeading,
                        endPoint: .bottomTrailing
                    )
                )
            Image(systemName: systemImage)
                .font(.system(size: size * 0.52, weight: .semibold))
                .foregroundStyle(.white)
        }
        .frame(width: size, height: size)
        .shadow(color: color.opacity(0.28), radius: 3, y: 1)
    }
}

struct NativeStatusBadge: View {
    let text: String
    let color: Color
    var dot: Bool = true

    var body: some View {
        HStack(spacing: 5) {
            if dot {
                Circle()
                    .fill(color)
                    .frame(width: 6, height: 6)
                    .shadow(color: color.opacity(0.6), radius: 2)
            }
            Text(text)
                .font(.caption.weight(.medium))
                .lineLimit(1)
        }
        .padding(.horizontal, 8)
        .padding(.vertical, 3)
        .background(color.opacity(0.16), in: Capsule())
        .overlay(Capsule().strokeBorder(color.opacity(0.28), lineWidth: 0.75))
        .foregroundStyle(color)
    }
}

extension View {
    @ViewBuilder
    func nativeGlassCard(
        tint: Color? = nil,
        cornerRadius: CGFloat = 12,
        interactive: Bool = false
    ) -> some View {
        let shape = RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
        if #available(macOS 26.0, *) {
            if let tint {
                if interactive {
                    self.glassEffect(.regular.tint(tint).interactive(), in: shape)
                } else {
                    self.glassEffect(.regular.tint(tint), in: shape)
                }
            } else {
                if interactive {
                    self.glassEffect(.regular.interactive(), in: shape)
                } else {
                    self.glassEffect(.regular, in: shape)
                }
            }
        } else {
            self
                .background(.ultraThinMaterial, in: shape)
                .background {
                    if let tint { shape.fill(tint) }
                }
                .overlay {
                    shape
                        .strokeBorder(
                            LinearGradient(
                                colors: [Color.white.opacity(0.24), Color.primary.opacity(0.08)],
                                startPoint: .top,
                                endPoint: .bottom
                            ),
                            lineWidth: 0.85
                        )
                        .allowsHitTesting(false)
                }
        }
    }

    func nativeContentCard(cornerRadius: CGFloat = 10) -> some View {
        let shape = RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
        return self
            .background(Color(nsColor: .controlBackgroundColor).opacity(0.62), in: shape)
            .overlay {
                shape
                    .strokeBorder(Color.primary.opacity(0.08), lineWidth: 0.85)
                    .allowsHitTesting(false)
            }
    }

    func nativeTableChrome() -> some View {
        let shape = RoundedRectangle(cornerRadius: 10, style: .continuous)
        return self
            .tableStyle(.inset(alternatesRowBackgrounds: true))
            .clipShape(shape)
            .overlay {
                shape
                    .strokeBorder(
                        LinearGradient(
                            colors: [Color.white.opacity(0.18), Color.primary.opacity(0.08)],
                            startPoint: .top,
                            endPoint: .bottom
                        ),
                        lineWidth: 0.85
                    )
                    .allowsHitTesting(false)
            }
    }
}
