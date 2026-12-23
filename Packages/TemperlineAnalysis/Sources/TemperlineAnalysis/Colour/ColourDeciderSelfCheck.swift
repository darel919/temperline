// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import simd

enum SelfCheckFailure: Hashable, CaseIterable {
    case clipping
    case skin
    case tint
    case noise
    case colourfulness
}

extension ColourDecider {
    static let skinCentreDegrees = 125.0
    static let skinHalfWidthDegrees = 25.0

    static func selfChecked(_ values: ColourValues, _ statistics: ShotStatistics) -> ColourValues {
        var candidate = values
        for _ in 0..<3 {
            let failures = selfCheckFailures(candidate, statistics)
            if failures.isEmpty { return candidate }
            candidate = halved(candidate, for: failures)
        }
        return selfCheckFailures(candidate, statistics).isEmpty ? candidate : safeLift()
    }

    static func safeLift() -> ColourValues {
        ColourValues(contrast: 1.03, colour: 1.04)
    }

    static func selfCheckFailures(_ values: ColourValues, _ statistics: ShotStatistics) -> Set<SelfCheckFailure> {
        var failures: Set<SelfCheckFailure> = []
        if newlyClippedShare(values, statistics) > ColourLimits.newlyClippedShare {
            failures.insert(.clipping)
        }
        if !tintImproved(values, statistics) { failures.insert(.tint) }
        if !skinImproved(values, statistics) { failures.insert(.skin) }
        if noiseIncrease(values, statistics) > ColourLimits.noiseIncrease { failures.insert(.noise) }
        if predictedColourfulness(values, statistics) > ColourLimits.healthyColourfulness {
            failures.insert(.colourfulness)
        }
        return failures
    }

    static func newlyClippedShare(_ values: ColourValues, _ statistics: ShotStatistics) -> Double {
        let before = clippedShare(statistics.brightness.displayed, values: .identity)
        let after = clippedShare(statistics.brightness.displayed, values: values)
        return max(0, after - before)
    }

    static func clippedShare(_ brightness: BrightnessPercentiles, values: ColourValues) -> Double {
        let fractions = [0.005, 0.05, 0.5, 0.95, 0.995]
        let offsets = zip(fractions, brightness.all).map { fraction, value in
            (fraction, ToneMath.offsetLuma(value, black: values.black, white: values.white))
        }
        let toned = zip(fractions, brightness.all).map { fraction, value in
            (fraction, ToneMath.tone(
                value,
                black: values.black,
                white: values.white,
                gamma: values.gamma,
                contrast: values.contrast
            ))
        }
        return clippedLow(offsets) + clippedHigh(toned)
    }

    static func clippedLow(_ points: [(Double, Float)]) -> Double {
        guard let first = points.first, first.1 < 0 else { return 0 }
        for index in 0..<(points.count - 1) where points[index].1 < 0 && points[index + 1].1 >= 0 {
            let span = points[index + 1].1 - points[index].1
            let t = span > 0 ? -points[index].1 / span : 0
            return points[index].0 + Double(t) * (points[index + 1].0 - points[index].0)
        }
        return points[points.count - 1].0
    }

    static func clippedHigh(_ points: [(Double, Float)]) -> Double {
        guard let last = points.last, last.1 > 1 else { return 0 }
        guard let first = points.first, first.1 <= 1 else { return 1 - points[0].0 }
        for index in 0..<(points.count - 1) where points[index].1 <= 1 && points[index + 1].1 > 1 {
            let span = points[index + 1].1 - points[index].1
            let t = span > 0 ? (1 - points[index].1) / span : 0
            let crossing = points[index].0 + Double(t) * (points[index + 1].0 - points[index].0)
            return 1 - crossing
        }
        return 0
    }

    static func tintImproved(_ values: ColourValues, _ statistics: ShotStatistics) -> Bool {
        let original = statistics.midTint
        guard ToneMath.magnitude(original) > minimumEstimate else { return true }
        guard ToneMath.magnitude(values.midTint) > 1e-6 else { return true }
        let remaining = original - values.midTint
        guard ToneMath.magnitude(remaining) < ToneMath.magnitude(original) else { return false }
        return ToneMath.dot(remaining, original) >= 0
    }

    static func skinImproved(_ values: ColourValues, _ statistics: ShotStatistics) -> Bool {
        guard let skin = statistics.skinTint, statistics.faceCount > 0 else { return true }
        let before = skinDistance(skin)
        let after = skinDistance(skin - values.midTint)
        return after <= before + 0.0001
    }

    static func skinDistance(_ tint: SIMD2<Float>) -> Double {
        guard ToneMath.magnitude(tint) > 1e-5 else { return 0 }
        let hue = atan2(Double(tint.y), Double(tint.x)) * 180 / .pi
        let delta = abs(hue - skinCentreDegrees)
        let wrapped = min(delta, 360 - delta)
        return max(0, wrapped - skinHalfWidthDegrees)
    }

    static func noiseIncrease(_ values: ColourValues, _ statistics: ShotStatistics) -> Double {
        let contrast = Double(max(values.contrast, 0.01))
        let colour = Double(max(values.colour, 0.01))
        let visibleNoise = Double(min(max(statistics.noise * 40, 0.2), 1))
        return contrast * (1 + (colour - 1) * 0.8 * visibleNoise)
    }

    static func predictedColourfulness(_ values: ColourValues, _ statistics: ShotStatistics) -> Double {
        Double(statistics.colourfulness) * Double(values.colour) * (1 + Double(values.contrast - 1) * 0.5)
    }

    static func halved(_ values: ColourValues, for failures: Set<SelfCheckFailure>) -> ColourValues {
        var result = values
        if failures.contains(.clipping) {
            result.black *= 0.5
            result.white *= 0.5
            result.contrast = 1 + (result.contrast - 1) * 0.5
        }
        if failures.contains(.tint) || failures.contains(.skin) {
            result.shadowTint *= 0.5
            result.midTint *= 0.5
            result.highlightTint *= 0.5
        }
        if failures.contains(.skin) || failures.contains(.noise) || failures.contains(.colourfulness) {
            result.colour = 1 + (result.colour - 1) * 0.5
        }
        if failures.contains(.noise) {
            result.contrast = 1 + (result.contrast - 1) * 0.5
        }
        return result
    }
}
