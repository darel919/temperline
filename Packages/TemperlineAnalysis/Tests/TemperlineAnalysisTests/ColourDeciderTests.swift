// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import Testing

@testable import TemperlineAnalysis

struct ColourDeciderTests {
    @Test func neutralClipGetsOnlyLift() {
        let values = ColourDecider.correction(for: ShotStatistics()).primary
        #expect(values.midTint == .zero)
        #expect(values.shadowTint == .zero)
        #expect(values.highlightTint == .zero)
        #expect(values.black == 0)
        #expect(values.white == 0)
        #expect(values.gamma == 1)
        #expect(values.contrast > 1)
        #expect(values.colour > 1)
    }

    @Test func monochromeKeepsColourAtOne() {
        let values = ColourDecider.correction(for: ShotStatistics(isMonochrome: true)).primary
        #expect(values.colour == 1)
        #expect(values.midTint == .zero)
        #expect(values.highlightTint == .zero)
        #expect(values.contrast > 1)
    }

    @Test func nightShotCorrectsContrastOnly() {
        let values = ColourDecider.correction(for: ShotStatistics(isNightShot: true)).primary
        #expect(values.colour == 1)
        #expect(values.midTint == .zero)
        #expect(values.black == 0)
        #expect(values.white == 0)
        #expect(values.gamma == 1)
        #expect(values.contrast >= 1.03)
    }

    @Test func nightStaysDark() {
        let brightness = BrightnessPercentiles(p0_5: 0.02, p5: 0.05, p50: 0.2, p95: 0.5, p99_5: 0.6)
        let values = ColourDecider.correction(for: ShotStatistics(brightness: brightness, sceneKind: .night)).primary
        #expect(values.white == 0)
        #expect(values.gamma > 0.95)
    }

    @Test func sunsetKeepsItsWarmth() {
        let warm = SIMD2<Float>(-0.03, 0.03)
        let statistics = ShotStatistics(
            shadowTint: warm,
            midTint: warm,
            highlightTint: warm,
            sceneKind: .sunset
        )
        let values = ColourDecider.correction(for: statistics).primary
        #expect(values.midTint == .zero)
        #expect(values.contrast < 1.06)
    }

    @Test func conflictingTintsGiveNoCastCorrection() {
        let statistics = ShotStatistics(
            shadowTint: SIMD2(0.04, 0),
            midTint: .zero,
            highlightTint: SIMD2(-0.04, 0)
        )
        let correction = ColourDecider.correction(for: statistics)
        #expect(correction.confidence == 0)
        #expect(correction.primary.shadowTint == .zero)
        #expect(correction.primary.midTint == .zero)
        #expect(correction.primary.highlightTint == .zero)
    }

    @Test func greenCastIsRemovedAtEightyPercent() {
        let tint = SIMD2<Float>(-0.03, -0.03)
        let statistics = ShotStatistics(shadowTint: tint, midTint: tint, highlightTint: tint)
        let values = ColourDecider.correction(for: statistics).primary
        #expect(abs(values.midTint.x - tint.x * 0.8) < 0.002)
        #expect(abs(values.midTint.y - tint.y * 0.8) < 0.002)
    }

    @Test func warmCastIsRemovedAtFiftyPercent() {
        let tint = SIMD2<Float>(-0.03, 0.03)
        let statistics = ShotStatistics(shadowTint: tint, midTint: tint, highlightTint: tint)
        let values = ColourDecider.correction(for: statistics).primary
        #expect(abs(values.midTint.x - tint.x * 0.5) < 0.002)
        #expect(abs(values.midTint.y - tint.y * 0.5) < 0.002)
    }

    @Test func agreementConfidenceUsesThreeAndEightDegrees() {
        let base = SIMD2<Float>(0.05, 0)
        #expect(ColourDecider.agreementConfidence([base, rotated(base, 2)]) == 1)
        #expect(ColourDecider.agreementConfidence([base, rotated(base, 3)]) > 0.99)
        #expect(ColourDecider.agreementConfidence([base, rotated(base, 10)]) == 0)
        let half = ColourDecider.agreementConfidence([base, rotated(base, 5.5)])
        #expect(abs(half - 0.5) < 0.02)
    }

    @Test func confidentDisagreementZeroesConfidence() {
        let statistics = ShotStatistics(
            shadowTint: SIMD2(0.05, 0),
            midTint: SIMD2(0, 0.05),
            highlightTint: SIMD2(-0.05, 0)
        )
        #expect(ColourDecider.correction(for: statistics).confidence < 0.2)
    }

    @Test func selfCheckRejectsDeliberatelyBadCorrection() {
        let bad = ColourValues(
            black: -40,
            white: 60,
            gamma: 0.5,
            contrast: 4,
            colour: 3,
            midTint: SIMD2(0.2, -0.2)
        )
        let failures = ColourDecider.selfCheckFailures(bad, ShotStatistics())
        #expect(failures.contains(.clipping))
        #expect(failures.contains(.noise))
        #expect(failures.contains(.colourfulness))
    }

    @Test func selfCheckPassesAGentleLift() {
        let failures = ColourDecider.selfCheckFailures(ColourValues(contrast: 1.06, colour: 1.08), ShotStatistics())
        #expect(failures.isEmpty)
    }

    @Test func selfCheckHalvesUntilItPasses() {
        let statistics = ShotStatistics(colourfulness: 0.58)
        let values = ColourDecider.selfChecked(ColourValues(colour: 1.25), statistics)
        #expect(values.colour < 1.25)
        #expect(ColourDecider.selfCheckFailures(values, statistics).isEmpty)
    }

    @Test func noisyDarkFootageGetsLessColour() {
        let clean = ColourDecider.correction(for: ShotStatistics(noise: 0.01, colourfulness: 0)).primary
        let noisy = ColourDecider.correction(for: ShotStatistics(noise: 0.2, colourfulness: 0)).primary
        #expect(noisy.colour < clean.colour)
    }

    @Test func colourfulFootageGetsLessColour() {
        let muted = ColourDecider.correction(for: ShotStatistics(colourfulness: 0.02)).primary
        let vivid = ColourDecider.correction(for: ShotStatistics(colourfulness: 0.5)).primary
        #expect(vivid.colour < muted.colour)
    }

    @Test func murkyClipIsOpenedUp() {
        let brightness = BrightnessPercentiles(p0_5: 0.2, p5: 0.3, p50: 0.25, p95: 0.6, p99_5: 0.7)
        let values = ColourDecider.correction(for: ShotStatistics(brightness: brightness)).primary
        #expect(values.black < 0)
        #expect(values.white > 0)
        #expect(values.gamma < 1)
    }

    @Test func unsureSceneGetsHalfTheFix() {
        let brightness = BrightnessPercentiles(p0_5: 0.2, p5: 0.3, p50: 0.25, p95: 0.6, p99_5: 0.7)
        let certain = ColourDecider.correction(for: ShotStatistics(brightness: brightness, sceneKind: .indoor)).primary
        let unsure = ColourDecider.correction(for: ShotStatistics(brightness: brightness, sceneKind: .unsure)).primary
        #expect(abs(unsure.black) <= abs(certain.black))
        #expect(unsure.contrast > 1)
    }

    @Test func quarterTintDriftProducesUpToFourSteps() {
        let quarters: [SIMD2<Float>] = [SIMD2(0.03, 0), SIMD2(-0.03, 0), SIMD2(0.03, 0), SIMD2(-0.03, 0)]
        let correction = ColourDecider.correction(for: ShotStatistics(quarterTints: quarters))
        #expect(correction.steps.count == 4)
        #expect(correction.reason.contains(.driftBlended))
    }

    @Test func steadyShotHasOneStep() {
        let steady = SIMD2<Float>(0.01, 0)
        let correction = ColourDecider.correction(for: ShotStatistics(quarterTints: [steady, steady, steady, steady]))
        #expect(correction.steps.count == 1)
    }

    @Test func aShotThatBrightensIsCorrectedSectionBySection() {
        let dim = ToneStatistics(
            brightness: BrightnessPercentiles(p0_5: 0.08, p5: 0.1, p50: 0.2, p95: 0.5, p99_5: 0.6), meanLuma: 0.2)
        let bright = ToneStatistics()
        let correction = ColourDecider.correction(for: ShotStatistics(sections: [dim, dim, bright, bright]))
        #expect(correction.steps.count == 4)
        #expect(correction.steps.first?.gamma ?? 1 < correction.steps.last?.gamma ?? 0)
        #expect(correction.steps.first?.white ?? 0 > correction.steps.last?.white ?? 0)
    }

    @Test func correctionsStayWithinHardLimitsForRandomStatistics() {
        var generator = SplitMix64(seed: 7)
        for _ in 0..<200 {
            let statistics = randomStatistics(&generator)
            let correction = ColourDecider.correction(for: statistics)
            #expect((1...4).contains(correction.steps.count))
            #expect((0...1).contains(correction.confidence))
            for step in correction.steps {
                #expect(ColourDecider.withinLimits(step))
            }
        }
    }

    @Test func correctionRoundTripsThroughCodable() throws {
        let correction = ColourDecider.correction(for: ShotStatistics(midTint: SIMD2(-0.03, 0.01)))
        let data = try JSONEncoder().encode(correction)
        let decoded = try JSONDecoder().decode(ShotCorrection.self, from: data)
        #expect(decoded == correction)
    }

    private func rotated(_ value: SIMD2<Float>, _ degrees: Float) -> SIMD2<Float> {
        let radians = degrees * .pi / 180
        return SIMD2(
            cos(radians) * value.x - sin(radians) * value.y,
            sin(radians) * value.x + cos(radians) * value.y
        )
    }

    private func randomStatistics(_ generator: inout SplitMix64) -> ShotStatistics {
        let samples = (0..<5).map { _ in Float.random(in: 0...1, using: &generator) }.sorted()
        let brightness = BrightnessPercentiles(
            p0_5: samples[0],
            p5: samples[1],
            p50: samples[2],
            p95: samples[3],
            p99_5: samples[4]
        )
        return ShotStatistics(
            brightness: brightness,
            clippedShare: Float.random(in: 0...0.2, using: &generator),
            noise: Float.random(in: 0...0.3, using: &generator),
            colourfulness: Float.random(in: 0...1, using: &generator),
            meanLuma: Float.random(in: 0...1, using: &generator),
            shadowTint: randomTint(&generator),
            midTint: randomTint(&generator),
            highlightTint: randomTint(&generator),
            quarterTints: (0..<4).map { _ in randomTint(&generator) },
            skinTint: Bool.random(using: &generator) ? randomTint(&generator) : nil,
            faceCount: Int.random(in: 0...3, using: &generator),
            sceneKind: SceneKind.allCases.randomElement(using: &generator) ?? .unsure,
            isMonochrome: Bool.random(using: &generator),
            isNightShot: Bool.random(using: &generator)
        )
    }

    private func randomTint(_ generator: inout SplitMix64) -> SIMD2<Float> {
        SIMD2(
            Float.random(in: -0.3...0.3, using: &generator),
            Float.random(in: -0.3...0.3, using: &generator)
        )
    }
}

struct DriftSafetyTests {
    private let quarters: [SIMD2<Float>] = [SIMD2(0.04, 0), SIMD2(-0.04, 0), SIMD2(0, 0.04), SIMD2(0, -0.04)]

    @Test func driftNeverReintroducesATintAProtectedSceneRemoved() {
        let correction = ColourDecider.correction(
            for: ShotStatistics(quarterTints: quarters, sceneKind: .forest))
        #expect(correction.steps.allSatisfy { $0.midTint == .zero && $0.highlightTint == .zero })
    }

    @Test func driftIsNotCorrectedWithoutConfidenceInTheCast() {
        let correction = ColourDecider.correction(
            for: ShotStatistics(
                shadowTint: SIMD2(0.04, 0), midTint: SIMD2(0, 0.04), highlightTint: SIMD2(-0.04, 0),
                quarterTints: quarters))
        #expect(correction.steps.allSatisfy { $0.midTint == .zero })
    }
}
