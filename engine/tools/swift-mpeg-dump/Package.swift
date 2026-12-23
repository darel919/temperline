// swift-tools-version: 6.2
// SPDX-License-Identifier: AGPL-3.0-only
import PackageDescription

let package = Package(
    name: "swift-mpeg-dump",
    platforms: [.macOS(.v26)],
    dependencies: [.package(path: "../../../Packages/TemperlineMPEG")],
    targets: [
        .executableTarget(
            name: "swift-mpeg-dump",
            dependencies: [.product(name: "TemperlineMPEG", package: "TemperlineMPEG")],
            swiftSettings: [.swiftLanguageMode(.v6), .treatAllWarnings(as: .error)])
    ]
)
