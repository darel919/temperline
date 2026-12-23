// swift-tools-version: 6.2
// SPDX-License-Identifier: AGPL-3.0-only
import PackageDescription

let strict: [SwiftSetting] = [.swiftLanguageMode(.v6), .treatAllWarnings(as: .error)]

let package = Package(
    name: "TemperlineUpdate",
    platforms: [.macOS(.v26)],
    products: [.library(name: "TemperlineUpdate", targets: ["TemperlineUpdate"])],
    targets: [
        .target(name: "TemperlineUpdate", swiftSettings: strict),
        .executableTarget(name: "temperline-release", dependencies: ["TemperlineUpdate"], swiftSettings: strict),
        .testTarget(name: "TemperlineUpdateTests", dependencies: ["TemperlineUpdate"], swiftSettings: strict),
    ]
)
