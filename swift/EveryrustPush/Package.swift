// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "EveryrustPush",
    platforms: [.iOS(.v18)],
    products: [.library(name: "EveryrustPush", targets: ["EveryrustPush"])],
    dependencies: [
        .package(path: "../EveryrustUI"),
        .package(path: "../EveryrustNotifications"),
    ],
    targets: [
        .target(name: "EveryrustPush", dependencies: ["EveryrustUI", "EveryrustNotifications"])
    ]
)
