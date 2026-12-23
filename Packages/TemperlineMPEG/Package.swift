// swift-tools-version: 6.2
// SPDX-License-Identifier: AGPL-3.0-only
import PackageDescription

let strict: [SwiftSetting] = [.swiftLanguageMode(.v6), .treatAllWarnings(as: .error)]
let rust = Context.environment["TEMPERLINE_RUST_ENGINE"] == "1"

let package = Package(
    name: "TemperlineMPEG",
    platforms: [.macOS(.v26)],
    products: [.library(name: "TemperlineMPEG", targets: ["TemperlineMPEG"])],
    dependencies: rust ? [.package(path: "../TemperlineRust")] : [],
    targets: [
        .target(
            name: "TemperlineMPEG", dependencies: rust ? ["TemperlineRust"] : [],
            exclude: rust ? ["Video/VideoReader.swift"] : ["Rust"], swiftSettings: strict),
        .testTarget(name: "TemperlineMPEGTests", dependencies: ["TemperlineMPEG", ], swiftSettings: strict),
    ]
)
