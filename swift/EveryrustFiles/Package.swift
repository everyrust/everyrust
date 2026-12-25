// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "EveryrustFiles",
    platforms: [.iOS(.v18)],
    products: [.library(name: "EveryrustFiles", targets: ["EveryrustFiles"])],
    dependencies: [.package(path: "../EveryrustUI")],
    targets: [
        .target(name: "EveryrustFiles", dependencies: ["EveryrustUI"])
    ]
)
