// swift-tools-version: 6.2
// SPDX-License-Identifier: AGPL-3.0-only
import PackageDescription

let package = Package(
    name: "temperline-quality",
    platforms: [.macOS(.v26)],
    dependencies: [
        .package(path: "../../Packages/TemperlineMedia"),
        .package(path: "../../Packages/TemperlineRust"),
    ],
    targets: [
        .executableTarget(
            name: "temperline-quality",
            dependencies: ["TemperlineMedia", "TemperlineRust"],
            swiftSettings: [.swiftLanguageMode(.v6), .treatAllWarnings(as: .error)])
    ]
)
