// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "EveryrustPhotos",
    platforms: [.iOS(.v18)],
    products: [.library(name: "EveryrustPhotos", targets: ["EveryrustPhotos"])],
    dependencies: [.package(path: "../EveryrustUI")],
    targets: [
        .target(name: "EveryrustPhotos", dependencies: ["EveryrustUI"])
    ]
)
