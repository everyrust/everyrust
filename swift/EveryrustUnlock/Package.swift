// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "EveryrustUnlock",
    platforms: [.iOS(.v18)],
    products: [.library(name: "EveryrustUnlock", targets: ["EveryrustUnlock"])],
    dependencies: [.package(path: "../EveryrustUI")],
    targets: [
        .target(name: "EveryrustUnlock", dependencies: ["EveryrustUI"])
    ]
)
