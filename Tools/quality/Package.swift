// swift-tools-version: 6.2
// SPDX-License-Identifier: AGPL-3.0-only
import PackageDescription

let package = Package(
    name: "temperline-quality",
    platforms: [.macOS(.v26)],
    dependencies: [
        .package(path: "../../Packages/TemperlineMPEG"),
        .package(path: "../../Packages/TemperlineAnalysis"),
        .package(path: "../../Packages/TemperlineEngine"),
        .package(path: "../../Packages/TemperlineMedia"),
    ],
    targets: [
        .executableTarget(
            name: "temperline-quality",
            dependencies: ["TemperlineMPEG", "TemperlineAnalysis", "TemperlineEngine", "TemperlineMedia"],
            swiftSettings: [.swiftLanguageMode(.v6), .treatAllWarnings(as: .error)])
    ]
)
