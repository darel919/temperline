// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import Testing

@testable import TemperlineAnalysis

struct ColourTableTests {
    @Test func identityTableIsIndexedYThenCbThenCr() {
        let table = ColourTable.identity
        #expect(ColourTable.size == 33)
        #expect(table.values.count == 33 * 33 * 33)
        #expect(table[0, 0, 0] == SIMD3<Float>(0, 0, 0))
        #expect(table[32, 32, 32] == SIMD3<Float>(1, 1, 1))
        #expect(table[5, 7, 9] == SIMD3<Float>(5.0 / 32, 7.0 / 32, 9.0 / 32))
        #expect(table.values[5 + 33 * (7 + 33 * 9)] == table[5, 7, 9])
    }

    @Test func autoColourOffWithZeroSlidersIsExactIdentity() {
        let strong = strongValues()
        let manual = ManualAdjustment(autoColour: false)
        #expect(ColourTable.bake(values: strong, manual: manual) == ColourTable.identity)
    }

    @Test func zeroAmountIsExactIdentity() {
        let manual = ManualAdjustment(autoColour: true, amount: 0)
        #expect(ColourTable.bake(values: strongValues(), manual: manual) == ColourTable.identity)
    }

    @Test func neutralAutoAndNeutralManualIsExactIdentity() {
        #expect(ColourTable.bake(values: .identity, manual: .neutral) == ColourTable.identity)
    }

    @Test func greenTintPushesMidGreyTowardsMagenta() {
        let table = ColourTable.bake(values: ColourValues(midTint: SIMD2(-0.03, -0.03)), manual: .neutral)
        let output = table[16, 16, 16]
        #expect(output.y > 0.5)
        #expect(output.z > 0.5)
    }

    @Test func blueTintPushesMidGreyTowardsWarm() {
        let table = ColourTable.bake(values: ColourValues(midTint: SIMD2(0.03, -0.03)), manual: .neutral)
        let output = table[16, 16, 16]
        #expect(output.y < 0.5)
        #expect(output.z > 0.5)
    }

    @Test func contrastSpreadsLumaAroundTheMiddle() {
        let table = ColourTable.bake(values: ColourValues(contrast: 1.12), manual: .neutral)
        #expect(table[8, 16, 16].x < Float(8) / 32)
        #expect(table[24, 16, 16].x > Float(24) / 32)
        #expect(abs(table[16, 16, 16].x - 0.5) < 0.01)
    }

    @Test func colourBoostPreservesHue() {
        let input = SIMD3<Float>(16.0 / 32, 13.0 / 32, 19.0 / 32)
        let boosted = ColourTable.bake(values: ColourValues(colour: 1.25), manual: .neutral)
        let before = input
        let after = boosted[16, 13, 19]
        #expect(chroma(after) > chroma(before))
        #expect(hueDifference(before, after) < 10)
    }

    @Test func extremeCorrectionsStayFiniteAndInRange() {
        let values = ColourValues(
            black: -14,
            white: 22,
            gamma: 0.85,
            contrast: 1.12,
            colour: 1.25,
            shadowTint: SIMD2(0.05, 0.05),
            midTint: SIMD2(-0.05, 0.05),
            highlightTint: SIMD2(0.05, -0.05)
        )
        let table = ColourTable.bake(values: values, manual: .neutral)
        for entry in table.values {
            #expect(entry.x.isFinite && entry.y.isFinite && entry.z.isFinite)
            #expect(entry.x >= -0.01 && entry.x <= 1.01)
            #expect(entry.y >= -0.01 && entry.y <= 1.01)
            #expect(entry.z >= -0.01 && entry.z <= 1.01)
        }
    }

    @Test func manualBrightnessRaisesMidGrey() {
        let table = ColourTable.bake(values: .identity, manual: ManualAdjustment(autoColour: false, brightness: 1))
        #expect(table[16, 16, 16].x > 0.5)
    }

    @Test func manualContrastSpreadsLuma() {
        let table = ColourTable.bake(values: .identity, manual: ManualAdjustment(autoColour: false, contrast: 1))
        #expect(table[8, 16, 16].x < Float(8) / 32)
        #expect(table[24, 16, 16].x > Float(24) / 32)
    }

    @Test func manualWarmthWarmsNeutralGrey() {
        let table = ColourTable.bake(values: .identity, manual: ManualAdjustment(autoColour: false, warmth: 1))
        let output = table[16, 16, 16]
        #expect(output.z > 0.5)
        #expect(output.y < 0.5)
    }

    @Test func manualColourSaturates() {
        let input = SIMD3<Float>(16.0 / 32, 13.0 / 32, 19.0 / 32)
        let table = ColourTable.bake(values: .identity, manual: ManualAdjustment(autoColour: false, colour: 1))
        #expect(chroma(table[16, 13, 19]) > chroma(input))
    }

    @Test func amountScalesTheAutomaticCorrection() {
        let values = ColourValues(midTint: SIMD2(-0.03, -0.03))
        let full = ColourTable.bake(values: values, manual: ManualAdjustment(autoColour: true, amount: 1))
        let half = ColourTable.bake(values: values, manual: ManualAdjustment(autoColour: true, amount: 0.5))
        let fullShift = full[16, 16, 16].y - 0.5
        let halfShift = half[16, 16, 16].y - 0.5
        #expect(fullShift > 0)
        #expect(halfShift > 0)
        #expect(halfShift < fullShift)
    }

    private func strongValues() -> ColourValues {
        ColourValues(
            black: -10,
            white: 15,
            gamma: 0.9,
            contrast: 1.1,
            colour: 1.2,
            shadowTint: SIMD2(0.03, -0.02),
            midTint: SIMD2(-0.02, 0.03),
            highlightTint: SIMD2(0.01, 0.01)
        )
    }

    private func chroma(_ value: SIMD3<Float>) -> Float {
        let tint = SIMD2(value.y - 0.5, value.z - 0.5)
        return (tint.x * tint.x + tint.y * tint.y).squareRoot()
    }

    private func hueDifference(_ first: SIMD3<Float>, _ second: SIMD3<Float>) -> Double {
        let firstHue = atan2(Double(first.z - 0.5), Double(first.y - 0.5))
        let secondHue = atan2(Double(second.z - 0.5), Double(second.y - 0.5))
        let difference = abs(firstHue - secondHue) * 180 / .pi
        return min(difference, 360 - difference)
    }
}
