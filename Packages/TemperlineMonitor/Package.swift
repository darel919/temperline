// swift-tools-version: 6.2
// SPDX-License-Identifier: AGPL-3.0-only
import PackageDescription

let strict: [SwiftSetting] = [.swiftLanguageMode(.v6), .treatAllWarnings(as: .error)]

let package = Package(
    name: "TemperlineMonitor",
    platforms: [.macOS(.v26)],
    products: [.library(name: "TemperlineMonitor", targets: ["TemperlineMonitor"])],
    dependencies: [
    ],
    targets: [
        .target(name: "TemperlineMonitor", dependencies: [], swiftSettings: strict + [.define("UNDOCUMENTED_SENSORS")]),
        .testTarget(name: "TemperlineMonitorTests", dependencies: ["TemperlineMonitor", ], swiftSettings: strict),
    ]
)
