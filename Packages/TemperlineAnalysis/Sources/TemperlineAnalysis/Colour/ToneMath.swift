// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import simd

enum ToneMath {
    static let pivot: Float = 0.5
    static let headroom: Float = 0.05

    static func tone(_ luma: Float, black: Float, white: Float, gamma: Float, contrast: Float) -> Float {
        let offset = offsetLuma(luma, black: black, white: white)
        let curved = pivot * pow(max(offset, 0) / pivot, max(gamma, 0.01))
        let strength = min(max(contrast - 1, 0), 0.5)
        return curved + (smoothstep(curved) - curved) * strength
    }

    static func displayed(_ level: Float) -> Float {
        min(max((level * 255 - 16) / 219, 0), 1)
    }

    static func offsetLuma(_ luma: Float, black: Float, white: Float) -> Float {
        luma + (black + (white - black) * luma) / 255
    }

    static func smoothstep(_ value: Float) -> Float {
        let x = min(max(value, 0), 1)
        return x * x * (3 - 2 * x)
    }

    static func scaleLuma(_ rgb: SIMD3<Float>, to luma: Float) -> SIMD3<Float> {
        let current = YCbCr.luma(rgb)
        guard current > 0.0001 else { return SIMD3(repeating: max(luma, 0)) }
        return rgb * (luma / current)
    }

    static func softClip(_ value: Float) -> Float {
        if value < 0 {
            return -headroom * (1 - exp(value / headroom))
        }
        if value > 1 {
            return 1 + headroom * (1 - exp(-(value - 1) / headroom))
        }
        return value
    }

    static func magnitude(_ value: SIMD2<Float>) -> Float {
        (value.x * value.x + value.y * value.y).squareRoot()
    }

    static func dot(_ first: SIMD2<Float>, _ second: SIMD2<Float>) -> Float {
        first.x * second.x + first.y * second.y
    }

    static func average(_ values: [SIMD2<Float>]) -> SIMD2<Float> {
        guard !values.isEmpty else { return .zero }
        let total = values.reduce(SIMD2<Float>.zero, +)
        return total / Float(values.count)
    }

    static func clampTint(_ value: SIMD2<Float>, limit: Float) -> SIMD2<Float> {
        let length = magnitude(value)
        guard length > limit, length > 0 else { return value }
        return value * (limit / length)
    }
}
