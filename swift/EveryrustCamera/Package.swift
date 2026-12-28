// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "EveryrustCamera",
    platforms: [.iOS(.v18)],
    products: [.library(name: "EveryrustCamera", targets: ["EveryrustCamera"])],
    dependencies: [.package(path: "../EveryrustUI")],
    targets: [
        .target(name: "EveryrustCamera", dependencies: ["EveryrustUI"])
    ]
)
