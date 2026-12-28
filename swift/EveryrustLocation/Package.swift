// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "EveryrustLocation",
    platforms: [.iOS(.v18)],
    products: [.library(name: "EveryrustLocation", targets: ["EveryrustLocation"])],
    dependencies: [.package(path: "../EveryrustUI")],
    targets: [
        .target(name: "EveryrustLocation", dependencies: ["EveryrustUI"])
    ]
)
