// swift-tools-version: 6.2
// SPDX-License-Identifier: AGPL-3.0-only
import PackageDescription

let strict: [SwiftSetting] = [.swiftLanguageMode(.v6), .treatAllWarnings(as: .error)]
let rust = Context.environment["TEMPERLINE_RUST_ENGINE"] == "1"
let variant: [SwiftSetting] = rust ? [.define("TEMPERLINE_RUST_ENGINE")] : []

let package = Package(
    name: "TemperlineMedia",
    platforms: [.macOS(.v26)],
    products: [.library(name: "TemperlineMedia", targets: ["TemperlineMedia"])],
    dependencies: [
        .package(path: "../TemperlineMPEG"),
        .package(path: "../TemperlineAnalysis"),
        .package(path: "../TemperlineEngine"),
    ],
    targets: [
        .target(name: "TemperlineMedia", dependencies: ["TemperlineMPEG", "TemperlineAnalysis", "TemperlineEngine"], swiftSettings: strict + variant),
        .testTarget(name: "TemperlineMediaTests", dependencies: ["TemperlineMedia", "TemperlineMPEG", "TemperlineAnalysis", "TemperlineEngine"], swiftSettings: strict),
    ]
)
