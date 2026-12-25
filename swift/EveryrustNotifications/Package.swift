// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "EveryrustNotifications",
    platforms: [.iOS(.v18)],
    products: [.library(name: "EveryrustNotifications", targets: ["EveryrustNotifications"])],
    dependencies: [.package(path: "../EveryrustUI")],
    targets: [
        .target(name: "EveryrustNotifications", dependencies: ["EveryrustUI"])
    ]
)
