// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import simd

enum ColourBake {
    static func transform(_ input: SIMD3<Float>, values: ColourValues) -> SIMD3<Float> {
        let rgb = YCbCr.toRGB(input)
        let linear = linearRGB(rgb)
        let balanced = applyBalance(linear, luma: ToneMath.displayed(input.x), values: values)
        let encoded = gammaRGB(balanced)
        let toned = ToneMath.tone(
            YCbCr.luma(encoded),
            black: values.black,
            white: values.white,
            gamma: values.gamma,
            contrast: values.contrast
        )
        let scaled = ToneMath.scaleLuma(encoded, to: toned)
        let saturated = applyColour(scaled, scale: values.colour)
        return YCbCr.fromRGB(softClip(saturated))
    }

    static func linearRGB(_ rgb: SIMD3<Float>) -> SIMD3<Float> {
        SIMD3(Transfer.toLinear(rgb.x), Transfer.toLinear(rgb.y), Transfer.toLinear(rgb.z))
    }

    static func gammaRGB(_ rgb: SIMD3<Float>) -> SIMD3<Float> {
        SIMD3(Transfer.toGamma(rgb.x), Transfer.toGamma(rgb.y), Transfer.toGamma(rgb.z))
    }

    static func softClip(_ rgb: SIMD3<Float>) -> SIMD3<Float> {
        SIMD3(ToneMath.softClip(rgb.x), ToneMath.softClip(rgb.y), ToneMath.softClip(rgb.z))
    }

    static func zoneWeights(_ luma: Float) -> SIMD3<Float> {
        let shadow = max(0, 1 - 2 * luma)
        let highlight = max(0, 2 * luma - 1)
        let mid = max(0, 1 - shadow - highlight)
        return SIMD3(shadow, mid, highlight)
    }

    static func applyBalance(_ linear: SIMD3<Float>, luma: Float, values: ColourValues) -> SIMD3<Float> {
        let weights = zoneWeights(luma)
        let one = SIMD3<Float>(repeating: 1)
        let shadow = (gains(for: values.shadowTint) - one) * weights.x
        let mid = (gains(for: values.midTint) - one) * weights.y
        let highlight = (gains(for: values.highlightTint) - one) * weights.z
        let combined = one + shadow + mid + highlight
        return linear * combined
    }

    static func gains(for tint: SIMD2<Float>) -> SIMD3<Float> {
        guard ToneMath.magnitude(tint) > 0 else { return SIMD3(repeating: 1) }
        let neutral: Float = 128.0 / 255
        let cast = YCbCr.toRGB(SIMD3(0.5, neutral + tint.x, neutral + tint.y))
        let castLinear = linearRGB(cast)
        let mean = max((castLinear.x + castLinear.y + castLinear.z) / 3, 0.0001)
        let raw = SIMD3(
            mean / max(castLinear.x, 0.0001),
            mean / max(castLinear.y, 0.0001),
            mean / max(castLinear.z, 0.0001)
        )
        return SIMD3(
            min(max(raw.x, 0.35), 2.8),
            min(max(raw.y, 0.35), 2.8),
            min(max(raw.z, 0.35), 2.8)
        )
    }

    static func applyColour(_ rgb: SIMD3<Float>, scale: Float) -> SIMD3<Float> {
        guard abs(scale - 1) > 0.0001 else { return rgb }
        let linear = linearRGB(SIMD3(max(rgb.x, 0), max(rgb.y, 0), max(rgb.z, 0)))
        var lab = Oklab.fromLinearRGB(linear)
        lab.y *= scale
        lab.z *= scale
        return gammaRGB(Oklab.toLinearRGB(lab))
    }
}
