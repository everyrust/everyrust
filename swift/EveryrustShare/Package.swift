// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "EveryrustShare",
    platforms: [.iOS(.v18)],
    products: [.library(name: "EveryrustShare", targets: ["EveryrustShare"])],
    dependencies: [.package(path: "../EveryrustUI")],
    targets: [
        .target(name: "EveryrustShare", dependencies: ["EveryrustUI"])
    ]
)
