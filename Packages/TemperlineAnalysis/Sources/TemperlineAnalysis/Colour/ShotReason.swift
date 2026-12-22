// SPDX-License-Identifier: AGPL-3.0-only

public struct ShotReason: OptionSet, Sendable, Hashable, Codable {
    public let rawValue: UInt32

    public init(rawValue: UInt32) {
        self.rawValue = rawValue
    }

    public static let removedGreenTint = ShotReason(rawValue: 1 << 0)
    public static let removedMagentaTint = ShotReason(rawValue: 1 << 1)
    public static let removedWarmCast = ShotReason(rawValue: 1 << 2)
    public static let removedCoolCast = ShotReason(rawValue: 1 << 3)
    public static let deepenedBlacks = ShotReason(rawValue: 1 << 4)
    public static let brightenedWhites = ShotReason(rawValue: 1 << 5)
    public static let openedShadows = ShotReason(rawValue: 1 << 6)
    public static let liftedContrast = ShotReason(rawValue: 1 << 7)
    public static let liftedColour = ShotReason(rawValue: 1 << 8)
    public static let heldBackNoise = ShotReason(rawValue: 1 << 9)
    public static let protectedFaces = ShotReason(rawValue: 1 << 10)
    public static let protectedScene = ShotReason(rawValue: 1 << 11)
    public static let driftBlended = ShotReason(rawValue: 1 << 12)
    public static let sameEventMatched = ShotReason(rawValue: 1 << 13)
    public static let noCastFound = ShotReason(rawValue: 1 << 14)

    public init(from decoder: Decoder) throws {
        rawValue = try decoder.singleValueContainer().decode(UInt32.self)
    }

    public func encode(to encoder: Encoder) throws {
        var container = encoder.singleValueContainer()
        try container.encode(rawValue)
    }
}
