// SPDX-License-Identifier: AGPL-3.0-only

import simd

public struct SceneHints: Sendable, Equatable, Codable {
    public var sceneKind: SceneKind
    public var labels: [String]
    public var faceCount: Int
    public var hasPeople: Bool
    public var isMonochrome: Bool
    public var isNightShot: Bool
    public var skinTint: SIMD2<Float>?

    public init(
        sceneKind: SceneKind = .unsure,
        labels: [String] = [],
        faceCount: Int = 0,
        hasPeople: Bool = false,
        isMonochrome: Bool = false,
        isNightShot: Bool = false,
        skinTint: SIMD2<Float>? = nil
    ) {
        self.sceneKind = sceneKind
        self.labels = labels
        self.faceCount = faceCount
        self.hasPeople = hasPeople
        self.isMonochrome = isMonochrome
        self.isNightShot = isNightShot
        self.skinTint = skinTint
    }

    public static let unknown = SceneHints()

    public static func fromLabels(_ labels: [String], faceCount: Int = 0) -> SceneHints {
        SceneHints(
            sceneKind: SceneKind(labels: labels),
            labels: labels,
            faceCount: faceCount,
            hasPeople: faceCount > 0
        )
    }
}
