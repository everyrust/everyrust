// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "EveryrustBackground",
    platforms: [.iOS(.v18)],
    products: [.library(name: "EveryrustBackground", targets: ["EveryrustBackground"])],
    dependencies: [.package(path: "../EveryrustUI")],
    targets: [.target(name: "EveryrustBackground", dependencies: ["EveryrustUI"])]
)
