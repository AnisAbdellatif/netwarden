// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "NetWardenPrototype",
    platforms: [.macOS(.v13)],
    products: [.executable(name: "NetWardenPrototype", targets: ["NetWardenPrototype"])],
    targets: [
        .executableTarget(name: "NetWardenPrototype"),
        .testTarget(name: "NetWardenPrototypeTests", dependencies: ["NetWardenPrototype"])
    ]
)
