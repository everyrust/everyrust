// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "EveryrustUI",
    platforms: [.iOS(.v18), .macOS(.v15)],
    products: [
        .library(name: "EveryrustUI", targets: ["EveryrustUI"]),
        .library(name: "EveryrustHost", targets: ["EveryrustHost"]),
    ],
    targets: [
        // Draws a UI tree with SwiftUI. Has no Rust code in it.
        .target(name: "EveryrustUI"),
        // Declares the C functions that `export_app!` defines in Rust.
        .target(name: "EveryrustFFI"),
        // Connects the two. An app that uses it has to link its Rust library.
        .target(name: "EveryrustHost", dependencies: ["EveryrustUI", "EveryrustFFI"]),
        .testTarget(
            name: "EveryrustUITests",
            dependencies: ["EveryrustUI"],
            resources: [.copy("Fixtures")]
        ),
    ]
)
