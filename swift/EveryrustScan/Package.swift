// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "EveryrustScan",
    platforms: [.iOS(.v18)],
    products: [.library(name: "EveryrustScan", targets: ["EveryrustScan"])],
    dependencies: [.package(path: "../EveryrustUI")],
    targets: [
        .target(name: "EveryrustScan", dependencies: ["EveryrustUI"])
    ]
)
