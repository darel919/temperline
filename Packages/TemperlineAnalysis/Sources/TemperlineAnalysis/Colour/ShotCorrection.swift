// SPDX-License-Identifier: AGPL-3.0-only

public struct ShotCorrection: Sendable, Equatable, Codable {
    public var steps: [ColourValues]
    public var confidence: Float
    public var reason: ShotReason

    public init(steps: [ColourValues], confidence: Float, reason: ShotReason) {
        self.steps = steps.isEmpty ? [.identity] : steps
        self.confidence = confidence
        self.reason = reason
    }

    public static let neutral = ShotCorrection(steps: [.identity], confidence: 0, reason: [])

    public var primary: ColourValues {
        steps.first ?? .identity
    }
}
