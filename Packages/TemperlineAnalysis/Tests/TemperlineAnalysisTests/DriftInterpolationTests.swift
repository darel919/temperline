// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import Testing
import simd

@testable import TemperlineAnalysis

struct DriftInterpolationTests {
    @Test func singleStepIsConstant() {
        let correction = ShotCorrection(steps: [ColourValues(black: -4)], confidence: 1, reason: [])
        #expect(correction.values(at: 0, duration: 10) == ColourValues(black: -4))
        #expect(correction.values(at: 9, duration: 10) == ColourValues(black: -4))
    }

    @Test func twoStepsBlendOverTwoSeconds() {
        let correction = ShotCorrection(steps: [ColourValues(black: -4), ColourValues(black: -8)], confidence: 1, reason: [])
        #expect(correction.values(at: 4, duration: 10).black == -4)
        #expect(abs(correction.values(at: 5, duration: 10).black - (-6)) < 0.01)
        #expect(correction.values(at: 6, duration: 10).black == -8)
        #expect(correction.values(at: 9, duration: 10).black == -8)
    }

    @Test func eachSectionGetsItsOwnValueInItsOwnTime() {
        let steps = [-2, -4, -6, -8].map { ColourValues(black: Float($0)) }
        let correction = ShotCorrection(steps: steps, confidence: 1, reason: [])
        for (index, step) in steps.enumerated() {
            #expect(correction.values(at: Double(index) * 10 + 5, duration: 40).black == step.black)
        }
    }

    @Test func blendNeverRunsPastAStep() {
        let correction = ShotCorrection(
            steps: [ColourValues(black: 0), ColourValues(black: -4), ColourValues(black: -8)],
            confidence: 1,
            reason: []
        )
        let start = correction.values(at: 0, duration: 10)
        let end = correction.values(at: 10, duration: 10)
        #expect(start.black == 0)
        #expect(end.black == -8)
        var previous: Float = 0
        for time in stride(from: 0.0, through: 10.0, by: 0.25) {
            let value = correction.values(at: time, duration: 10).black
            #expect(value <= previous + 0.001)
            previous = value
        }
    }

    @Test func shortShotBlendsOverItsWholeLength() {
        let correction = ShotCorrection(steps: [ColourValues(black: 0), ColourValues(black: -10)], confidence: 1, reason: [])
        let middle = correction.values(at: 0.5, duration: 1)
        #expect(middle.black < 0)
        #expect(middle.black > -10)
    }

    @Test func valuesRoundTripThroughCodable() throws {
        let values = ColourValues(
            black: -2,
            white: 4,
            gamma: 0.95,
            contrast: 1.05,
            colour: 1.1,
            shadowTint: SIMD2(0.01, -0.02),
            midTint: SIMD2(-0.01, 0.02),
            highlightTint: SIMD2(0.03, 0.01)
        )
        let data = try JSONEncoder().encode(values)
        let decoded = try JSONDecoder().decode(ColourValues.self, from: data)
        #expect(decoded == values)
    }
}
