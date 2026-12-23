// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import simd

public enum ColourDecider {
    public static let fullAgreementDegrees = 3.0
    public static let noAgreementDegrees = 8.0

    static let minimumEstimate: Float = 0.002
    static let greenAxis = SIMD2<Float>(-1, -1) * (1 / Float(2).squareRoot())
    static let orangeAxis = SIMD2<Float>(-1, 1) * (1 / Float(2).squareRoot())

    public static func corrections(for shots: [ShotStatistics]) -> [ShotCorrection] {
        shots.map(correction(for:))
    }

    public static func correction(for statistics: ShotStatistics) -> ShotCorrection {
        let (values, confidence) = steady(statistics)
        let steps = driftSteps(base: values, statistics: statistics, confidence: confidence)
        return ShotCorrection(
            steps: steps,
            confidence: confidence,
            reason: reasons(values, statistics, steps: steps)
        )
    }

    static func steady(_ statistics: ShotStatistics) -> (values: ColourValues, confidence: Float) {
        let estimates = tintEstimates(statistics)
        let confidence = agreementConfidence(estimates)
        let reference = ToneMath.average(estimates)
        var values = baseValues(statistics, confidence: confidence, reference: reference)
        applyProtection(&values, statistics)
        values = clamped(values)
        return (selfChecked(values, statistics), Float(confidence))
    }

    static func tintEstimates(_ statistics: ShotStatistics) -> [SIMD2<Float>] {
        var estimates: [SIMD2<Float>] = [
            statistics.shadowTint * 0.5 + statistics.midTint * 0.5,
            statistics.shadowTint * 0.2 + statistics.midTint * 0.35 + statistics.highlightTint * 0.45,
            statistics.highlightTint,
        ]
        if let skin = statistics.skinTint, statistics.faceCount > 0 {
            estimates.append(skin)
        }
        return estimates.filter { ToneMath.magnitude($0) >= minimumEstimate }
    }

    static func agreementConfidence(_ estimates: [SIMD2<Float>]) -> Double {
        guard estimates.count >= 2 else { return 1 }
        var maximum = 0.0
        for first in 0..<estimates.count {
            for second in (first + 1)..<estimates.count {
                maximum = max(maximum, angle(estimates[first], estimates[second]))
            }
        }
        if maximum <= fullAgreementDegrees { return 1 }
        if maximum >= noAgreementDegrees { return 0 }
        return (noAgreementDegrees - maximum) / (noAgreementDegrees - fullAgreementDegrees)
    }

    static func angle(_ first: SIMD2<Float>, _ second: SIMD2<Float>) -> Double {
        let denominator = Double(ToneMath.magnitude(first) * ToneMath.magnitude(second))
        guard denominator > 0 else { return 0 }
        let cosine = Double(ToneMath.dot(first, second)) / denominator
        return acos(min(max(cosine, -1), 1)) * 180 / .pi
    }

    static func baseValues(_ statistics: ShotStatistics, confidence: Double, reference: SIMD2<Float>) -> ColourValues {
        let confidenceScale = Float(confidence)
        return ColourValues(
            black: blackFix(statistics.brightness.displayed),
            white: whiteFix(statistics.brightness.displayed),
            gamma: gammaFix(statistics.brightness.displayed),
            contrast: contrastLift(statistics),
            colour: colourLift(statistics),
            shadowTint: castCorrection(statistics.shadowTint, reference: reference, confidence: confidenceScale),
            midTint: castCorrection(statistics.midTint, reference: reference, confidence: confidenceScale),
            highlightTint: castCorrection(statistics.highlightTint, reference: reference, confidence: confidenceScale)
        )
    }

    static func castCorrection(_ tint: SIMD2<Float>, reference: SIMD2<Float>, confidence: Float) -> SIMD2<Float> {
        guard confidence > 0 else { return .zero }
        if ToneMath.magnitude(reference) >= minimumEstimate, angle(tint, reference) > noAgreementDegrees {
            return .zero
        }
        let green = ToneMath.dot(tint, greenAxis) * 0.8
        let orange = ToneMath.dot(tint, orangeAxis) * 0.5
        return (greenAxis * green + orangeAxis * orange) * confidence
    }

    static func blackFix(_ brightness: BrightnessPercentiles) -> Float {
        guard brightness.p0_5 > 0.02 else { return 0 }
        let shadowDetailRoom = min(max((brightness.p50 - brightness.p0_5 - 0.05) / 0.15, 0), 1)
        return -min(14, (brightness.p0_5 - 0.012) * 255 * 0.7) * shadowDetailRoom
    }

    static func whiteFix(_ brightness: BrightnessPercentiles) -> Float {
        guard brightness.p99_5 < 0.95 else { return 0 }
        return min(22, (0.97 - brightness.p99_5) * 255 * 0.8)
    }

    static func gammaFix(_ brightness: BrightnessPercentiles) -> Float {
        guard brightness.p50 < 0.38 else { return 1 }
        let signal = min(brightness.p50 / 0.1, 1)
        return max(0.85, 1 - (0.38 - brightness.p50) * 0.6 * signal)
    }

    static func contrastLift(_ statistics: ShotStatistics) -> Float {
        var lift: Float = 1.06
        if statistics.brightness.displayed.spread > 0.86 { lift = 1.02 }
        if statistics.clippedShare > 0.02 { lift = min(lift, 1.03) }
        return lift
    }

    static func colourLift(_ statistics: ShotStatistics) -> Float {
        let muted = max(0, 0.25 - statistics.colourfulness)
        var boost = min(0.25, 0.08 + 0.8 * muted)
        let darkness = min(max(statistics.meanLuma * 3, 0.6), 1)
        let noiseHold = 1 - min(max(statistics.noise * 6, 0), 0.6)
        boost *= darkness * noiseHold
        return 1 + max(boost, 0.02)
    }

    static func reasons(_ values: ColourValues, _ statistics: ShotStatistics, steps: [ColourValues]) -> ShotReason {
        var reason: ShotReason = []
        let tint = values.midTint
        let green = ToneMath.dot(tint, greenAxis)
        let orange = ToneMath.dot(tint, orangeAxis)
        if green > 0.002 { reason.insert(.removedGreenTint) }
        if green < -0.002 { reason.insert(.removedMagentaTint) }
        if orange > 0.002 { reason.insert(.removedWarmCast) }
        if orange < -0.002 { reason.insert(.removedCoolCast) }
        if ToneMath.magnitude(tint) <= 0.002 { reason.insert(.noCastFound) }
        if values.black < -0.5 { reason.insert(.deepenedBlacks) }
        if values.white > 0.5 { reason.insert(.brightenedWhites) }
        if values.gamma < 0.99 { reason.insert(.openedShadows) }
        if values.contrast > 1.01 { reason.insert(.liftedContrast) }
        if values.colour > 1.01 { reason.insert(.liftedColour) }
        if statistics.noise > 0.05 { reason.insert(.heldBackNoise) }
        if statistics.faceCount > 0 { reason.insert(.protectedFaces) }
        if Protection(statistics) != .none { reason.insert(.protectedScene) }
        if steps.count > 1 { reason.insert(.driftBlended) }
        return reason
    }
}
