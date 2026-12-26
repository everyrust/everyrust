// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "EveryrustGoogleSignIn",
    platforms: [.iOS(.v18)],
    products: [.library(name: "EveryrustGoogleSignIn", targets: ["EveryrustGoogleSignIn"])],
    dependencies: [
        .package(path: "../EveryrustUI"),
        .package(url: "https://github.com/google/GoogleSignIn-iOS", from: "10.1.0"),
    ],
    targets: [
        .target(
            name: "EveryrustGoogleSignIn",
            dependencies: [
                "EveryrustUI",
                .product(name: "GoogleSignIn", package: "GoogleSignIn-iOS"),
                .product(name: "GoogleSignInSwift", package: "GoogleSignIn-iOS"),
            ])
    ]
)
