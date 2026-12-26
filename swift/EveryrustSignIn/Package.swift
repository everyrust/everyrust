// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "EveryrustSignIn",
    // The plugin is for iOS. The tests of the JSON run on a Mac.
    platforms: [.iOS(.v18), .macOS(.v15)],
    products: [.library(name: "EveryrustSignIn", targets: ["EveryrustSignIn"])],
    dependencies: [.package(path: "../EveryrustUI")],
    targets: [
        .target(name: "EveryrustSignIn", dependencies: ["EveryrustUI"]),
        .testTarget(name: "EveryrustSignInTests", dependencies: ["EveryrustSignIn"]),
    ]
)
