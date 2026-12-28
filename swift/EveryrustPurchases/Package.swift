// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "EveryrustPurchases",
    platforms: [.iOS(.v18)],
    products: [.library(name: "EveryrustPurchases", targets: ["EveryrustPurchases"])],
    dependencies: [.package(path: "../EveryrustUI")],
    targets: [
        .target(name: "EveryrustPurchases", dependencies: ["EveryrustUI"])
    ]
)
