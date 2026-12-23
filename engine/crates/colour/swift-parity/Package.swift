// swift-tools-version: 6.2
// SPDX-License-Identifier: AGPL-3.0-only
import PackageDescription

let package = Package(
    name: "ColourParity",
    platforms: [.macOS(.v26)],
    dependencies: [
        .package(path: "../../../../Packages/TemperlineAnalysis"),
        .package(path: "../../../../Packages/TemperlineMPEG"),
    ],
    targets: [
        .executableTarget(
            name: "ColourParity",
            dependencies: [
                .product(name: "TemperlineAnalysis", package: "TemperlineAnalysis"),
                .product(name: "TemperlineMPEG", package: "TemperlineMPEG"),
            ]
        ),
    ]
)
