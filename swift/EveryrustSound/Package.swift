// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "EveryrustSound",
    platforms: [.iOS(.v18)],
    products: [.library(name: "EveryrustSound", targets: ["EveryrustSound"])],
    dependencies: [.package(path: "../EveryrustUI")],
    targets: [
        .target(name: "EveryrustSound", dependencies: ["EveryrustUI"])
    ]
)
