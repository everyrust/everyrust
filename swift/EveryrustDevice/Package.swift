// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "EveryrustDevice",
    platforms: [.iOS(.v18)],
    products: [.library(name: "EveryrustDevice", targets: ["EveryrustDevice"])],
    dependencies: [.package(path: "../EveryrustUI")],
    targets: [
        .target(name: "EveryrustDevice", dependencies: ["EveryrustUI"])
    ]
)
