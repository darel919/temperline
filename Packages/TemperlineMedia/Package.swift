// swift-tools-version: 6.2
// SPDX-License-Identifier: AGPL-3.0-only
import PackageDescription

let strict: [SwiftSetting] = [.swiftLanguageMode(.v6), .treatAllWarnings(as: .error)]

let package = Package(
    name: "TemperlineMedia",
    platforms: [.macOS(.v26)],
    products: [.library(name: "TemperlineMedia", targets: ["TemperlineMedia"])],
    dependencies: [
        .package(path: "../TemperlineRust"),
    ],
    targets: [
        .target(name: "TemperlineMedia", dependencies: ["TemperlineRust"], swiftSettings: strict),
        .testTarget(name: "TemperlineMediaTests", dependencies: ["TemperlineMedia", "TemperlineRust"], swiftSettings: strict),
    ]
)
