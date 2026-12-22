// swift-tools-version: 6.2
// SPDX-License-Identifier: AGPL-3.0-only
import PackageDescription

let strict: [SwiftSetting] = [.swiftLanguageMode(.v6), .treatAllWarnings(as: .error)]

let package = Package(
    name: "TemperlineAnalysis",
    platforms: [.macOS(.v26)],
    products: [.library(name: "TemperlineAnalysis", targets: ["TemperlineAnalysis"])],
    dependencies: [
        .package(path: "../TemperlineMPEG"),
    ],
    targets: [
        .target(name: "TemperlineAnalysis", dependencies: ["TemperlineMPEG"], swiftSettings: strict),
        .testTarget(name: "TemperlineAnalysisTests", dependencies: ["TemperlineAnalysis", "TemperlineMPEG"], swiftSettings: strict),
    ]
)
