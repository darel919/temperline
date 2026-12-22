// swift-tools-version: 6.2
// SPDX-License-Identifier: AGPL-3.0-only
import PackageDescription

let strict: [SwiftSetting] = [.swiftLanguageMode(.v6), .treatAllWarnings(as: .error)]

let package = Package(
    name: "TemperlineEngine",
    platforms: [.macOS(.v26)],
    products: [.library(name: "TemperlineEngine", targets: ["TemperlineEngine"])],
    dependencies: [
        .package(path: "../TemperlineMPEG"),
        .package(path: "../TemperlineAnalysis"),
    ],
    targets: [
        .target(
            name: "TemperlineEngine", dependencies: ["TemperlineMPEG", "TemperlineAnalysis"],
            resources: [.process("Shaders")], swiftSettings: strict),
        .testTarget(name: "TemperlineEngineTests", dependencies: ["TemperlineEngine", "TemperlineMPEG", "TemperlineAnalysis"], swiftSettings: strict),
    ]
)
