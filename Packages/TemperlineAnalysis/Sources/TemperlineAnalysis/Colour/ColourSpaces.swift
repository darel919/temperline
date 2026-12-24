// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import simd

enum YCbCr {
    static func toRGB(_ value: SIMD3<Float>) -> SIMD3<Float> {
        let luma = (value.x * 255 - 16) / 219
        let blue = (value.y * 255 - 128) / 224
        let red = (value.z * 255 - 128) / 224
        return SIMD3(
            luma + 1.402 * red,
            luma - 0.344136 * blue - 0.714136 * red,
            luma + 1.772 * blue
        )
    }

    static func fromRGB(_ value: SIMD3<Float>) -> SIMD3<Float> {
        let luma = 0.299 * value.x + 0.587 * value.y + 0.114 * value.z
        let blue = (value.z - luma) / 1.772
        let red = (value.x - luma) / 1.402
        return SIMD3(
            (luma * 219 + 16) / 255,
            (blue * 224 + 128) / 255,
            (red * 224 + 128) / 255
        )
    }

    static func luma(_ rgb: SIMD3<Float>) -> Float {
        0.299 * rgb.x + 0.587 * rgb.y + 0.114 * rgb.z
    }
}

enum Transfer {
    static func toLinear(_ value: Float) -> Float {
        value < 0.081 ? value / 4.5 : pow((value + 0.099) / 1.099, 1 / 0.45)
    }

    static func toGamma(_ value: Float) -> Float {
        value < 0.018 ? 4.5 * value : 1.099 * pow(value, 0.45) - 0.099
    }
}
