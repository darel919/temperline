// swift-tools-version: 6.2
// SPDX-License-Identifier: AGPL-3.0-only
import PackageDescription

let package = Package(
    name: "swift-engine-dump",
    platforms: [.macOS(.v26)],
    dependencies: [
        .package(path: "../../../Packages/TemperlineEngine"),
        .package(path: "../../../Packages/TemperlineAnalysis"),
        .package(path: "../../../Packages/TemperlineMPEG"),
    ],
    targets: [
        .executableTarget(
            name: "swift-engine-dump",
            dependencies: ["TemperlineEngine", "TemperlineAnalysis", "TemperlineMPEG"],
            swiftSettings: [.swiftLanguageMode(.v6), .treatAllWarnings(as: .error)]),
    ]
)
