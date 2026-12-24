// swift-tools-version: 6.2
// SPDX-License-Identifier: AGPL-3.0-only
import PackageDescription

let library = Context.packageDirectory + "/../../engine/target/release"

let package = Package(
    name: "TemperlineRust",
    platforms: [.macOS(.v26)],
    products: [.library(name: "TemperlineRust", targets: ["TemperlineRust"])],
    targets: [
        .systemLibrary(name: "CTemperline"),
        .target(
            name: "TemperlineRust", dependencies: ["CTemperline"],
            swiftSettings: [.swiftLanguageMode(.v6), .treatAllWarnings(as: .error)],
            linkerSettings: [.unsafeFlags(["-L\(library)"])]),
        .testTarget(
            name: "TemperlineRustTests", dependencies: ["TemperlineRust"],
            swiftSettings: [.swiftLanguageMode(.v6), .treatAllWarnings(as: .error)]),
    ]
)
