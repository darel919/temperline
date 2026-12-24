// SPDX-License-Identifier: AGPL-3.0-only

import Testing
import simd

@testable import TemperlineAnalysis

struct ColourConversionTests {
    private let bars: [SIMD3<Float>] = [
        SIMD3(81, 90, 240),
        SIMD3(145, 54, 34),
        SIMD3(41, 240, 110),
    ]

    @Test func aNegligibleCorrectionKeepsSaturatedColours() {
        for bar in bars {
            let output = ColourBake.transform(bar / 255, values: ColourValues(contrast: 1.0001)) * 255
            #expect(abs(output.x - bar.x) < 1)
            #expect(abs(output.y - bar.y) < 1)
            #expect(abs(output.z - bar.z) < 1)
        }
    }

    @Test func aNegligibleTintLeavesGreyAlone() {
        let gains = ColourBake.gains(for: SIMD2(1e-6, 0))
        #expect(abs(gains.x - 1) < 0.001)
        #expect(abs(gains.y - 1) < 0.001)
        #expect(abs(gains.z - 1) < 0.001)
    }

    @Test func correctingTheMeasuredCastMakesGreyNeutral() {
        let input = SIMD3<Float>(126, 134, 123) / 255
        let tint = SIMD2<Float>(6, -5) / 255
        let output = ColourBake.transform(input, values: ColourValues(midTint: tint)) * 255
        #expect(abs(output.y - 128) < 0.5)
        #expect(abs(output.z - 128) < 0.5)
    }
}
