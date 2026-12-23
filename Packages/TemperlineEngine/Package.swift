// swift-tools-version: 6.2
// SPDX-License-Identifier: AGPL-3.0-only
import PackageDescription

let strict: [SwiftSetting] = [.swiftLanguageMode(.v6), .treatAllWarnings(as: .error)]
let rust = Context.environment["TEMPERLINE_RUST_ENGINE"] == "1"

let swiftEngine = [
    "VideoEngine.swift", "Cleanup", "Deinterlace", "Detail", "Metal", "Shaders", "Output/OutputRenderer.swift",
    "Output/RenderedFrame.swift",
]

var dependencies: [Package.Dependency] = [
    .package(path: "../TemperlineMPEG"),
    .package(path: "../TemperlineAnalysis"),
]
var linked: [Target.Dependency] = ["TemperlineMPEG", "TemperlineAnalysis"]
if rust {
    dependencies.append(.package(path: "../TemperlineRust"))
    linked.append("TemperlineRust")
}

let package = Package(
    name: "TemperlineEngine",
    platforms: [.macOS(.v26)],
    products: [.library(name: "TemperlineEngine", targets: ["TemperlineEngine"])],
    dependencies: dependencies,
    targets: [
        .target(
            name: "TemperlineEngine", dependencies: linked, exclude: rust ? swiftEngine : ["Rust"],
            resources: rust ? [] : [.process("Shaders")], swiftSettings: strict),
        .testTarget(name: "TemperlineEngineTests", dependencies: ["TemperlineEngine", "TemperlineMPEG", "TemperlineAnalysis"], swiftSettings: strict),
    ]
)
