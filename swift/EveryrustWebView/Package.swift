// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "EveryrustWebView",
    platforms: [.iOS(.v18)],
    products: [.library(name: "EveryrustWebView", targets: ["EveryrustWebView"])],
    dependencies: [.package(path: "../EveryrustUI")],
    targets: [
        .target(name: "EveryrustWebView", dependencies: ["EveryrustUI"])
    ]
)
