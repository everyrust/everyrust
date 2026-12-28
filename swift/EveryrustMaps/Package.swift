// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "EveryrustMaps",
    platforms: [.iOS(.v18)],
    products: [.library(name: "EveryrustMaps", targets: ["EveryrustMaps"])],
    dependencies: [.package(path: "../EveryrustUI")],
    targets: [
        .target(name: "EveryrustMaps", dependencies: ["EveryrustUI"])
    ]
)
