// SPDX-License-Identifier: AGPL-3.0-only

import simd

public struct ColourValues: Sendable, Equatable, Codable {
    public var black: Float
    public var white: Float
    public var gamma: Float
    public var contrast: Float
    public var colour: Float
    public var shadowTint: SIMD2<Float>
    public var midTint: SIMD2<Float>
    public var highlightTint: SIMD2<Float>

    public init(
        black: Float = 0,
        white: Float = 0,
        gamma: Float = 1,
        contrast: Float = 1,
        colour: Float = 1,
        shadowTint: SIMD2<Float> = .zero,
        midTint: SIMD2<Float> = .zero,
        highlightTint: SIMD2<Float> = .zero
    ) {
        self.black = black
        self.white = white
        self.gamma = gamma
        self.contrast = contrast
        self.colour = colour
        self.shadowTint = shadowTint
        self.midTint = midTint
        self.highlightTint = highlightTint
    }

    public static let identity = ColourValues()

    public var isIdentity: Bool {
        self == .identity
    }

    public func scaled(by amount: Float) -> ColourValues {
        ColourValues(
            black: black * amount,
            white: white * amount,
            gamma: 1 + (gamma - 1) * amount,
            contrast: 1 + (contrast - 1) * amount,
            colour: 1 + (colour - 1) * amount,
            shadowTint: shadowTint * amount,
            midTint: midTint * amount,
            highlightTint: highlightTint * amount
        )
    }

    public func blended(with other: ColourValues, amount: Float) -> ColourValues {
        let t = min(max(amount, 0), 1)
        return ColourValues(
            black: black + (other.black - black) * t,
            white: white + (other.white - white) * t,
            gamma: gamma + (other.gamma - gamma) * t,
            contrast: contrast + (other.contrast - contrast) * t,
            colour: colour + (other.colour - colour) * t,
            shadowTint: shadowTint + (other.shadowTint - shadowTint) * t,
            midTint: midTint + (other.midTint - midTint) * t,
            highlightTint: highlightTint + (other.highlightTint - highlightTint) * t
        )
    }
}
