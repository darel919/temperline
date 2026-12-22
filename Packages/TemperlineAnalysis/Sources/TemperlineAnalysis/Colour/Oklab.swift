// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import simd

enum Oklab {
    static func fromLinearRGB(_ rgb: SIMD3<Float>) -> SIMD3<Float> {
        let l = 0.4122214708 * rgb.x + 0.5363325363 * rgb.y + 0.0514459929 * rgb.z
        let m = 0.2119034982 * rgb.x + 0.6806995451 * rgb.y + 0.1073969566 * rgb.z
        let s = 0.0883024619 * rgb.x + 0.2817188376 * rgb.y + 0.6299787005 * rgb.z
        let lRoot = cubeRoot(l)
        let mRoot = cubeRoot(m)
        let sRoot = cubeRoot(s)
        return SIMD3(
            0.2104542553 * lRoot + 0.7936177850 * mRoot - 0.0040720468 * sRoot,
            1.9779984951 * lRoot - 2.4285922050 * mRoot + 0.4505937099 * sRoot,
            0.0259040371 * lRoot + 0.7827717662 * mRoot - 0.8086757660 * sRoot
        )
    }

    static func toLinearRGB(_ lab: SIMD3<Float>) -> SIMD3<Float> {
        let lRoot = lab.x + 0.3963377774 * lab.y + 0.2158037573 * lab.z
        let mRoot = lab.x - 0.1055613458 * lab.y - 0.0638541728 * lab.z
        let sRoot = lab.x - 0.0894841775 * lab.y - 1.2914855480 * lab.z
        let l = lRoot * lRoot * lRoot
        let m = mRoot * mRoot * mRoot
        let s = sRoot * sRoot * sRoot
        return SIMD3(
            4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
            -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
            -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s
        )
    }

    static func cubeRoot(_ value: Float) -> Float {
        value < 0 ? -pow(-value, 1 / 3) : pow(value, 1 / 3)
    }
}
