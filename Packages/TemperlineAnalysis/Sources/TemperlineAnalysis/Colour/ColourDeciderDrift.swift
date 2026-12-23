// SPDX-License-Identifier: AGPL-3.0-only

import simd

extension ColourDecider {
    static let driftAngleDegrees = 10.0
    static let driftMagnitude: Float = 0.02
    static let driftPull: Float = 0.8
    static let sectionCount = 4
    private static var toneTolerances: [(KeyPath<ColourValues, Float>, Float)] {
        [(\.black, 1.5), (\.white, 2), (\.gamma, 0.02), (\.contrast, 0.015), (\.colour, 0.03)]
    }

    static func driftSteps(base: ColourValues, statistics: ShotStatistics, confidence: Float) -> [ColourValues] {
        let tones = toneDrift(base: base, statistics: statistics)
        let tints = tintDrift(statistics, confidence: confidence)
        guard tones != nil || tints != nil else { return [base] }
        return (0..<sectionCount).map { index in
            var step = tones?[index] ?? base
            if let delta = tints?[index] {
                step.shadowTint = ToneMath.clampTint(step.shadowTint + delta, limit: ColourLimits.tintMagnitude)
                step.midTint = ToneMath.clampTint(step.midTint + delta, limit: ColourLimits.tintMagnitude)
                step.highlightTint = ToneMath.clampTint(step.highlightTint + delta, limit: ColourLimits.tintMagnitude)
            }
            return step
        }
    }

    static func tintDrift(_ statistics: ShotStatistics, confidence: Float) -> [SIMD2<Float>]? {
        let quarters = statistics.quarterTints
        let protection = Protection(statistics)
        guard quarters.count == sectionCount, confidence > 0, protection.allowsCastCorrection else { return nil }
        let mean = ToneMath.average(quarters)
        let magnitudeSpread = quarters.map { ToneMath.magnitude($0 - mean) }.max() ?? 0
        guard maximumAngle(quarters) > driftAngleDegrees || magnitudeSpread > driftMagnitude else { return nil }
        return quarters.map { protection.drift(($0 - mean) * driftPull * confidence) }
    }

    static func toneDrift(base: ColourValues, statistics: ShotStatistics) -> [ColourValues]? {
        guard statistics.sections.count == sectionCount else { return nil }
        let steps = statistics.sections.map { section in
            var local = statistics
            local.brightness = section.brightness
            local.clippedShare = section.clippedShare
            local.noise = section.noise
            local.colourfulness = section.colourfulness
            local.meanLuma = section.meanLuma
            let target = base.blended(with: steady(local).values, amount: driftPull)
            var step = base
            step.black = target.black
            step.white = target.white
            step.gamma = target.gamma
            step.contrast = target.contrast
            step.colour = target.colour
            return step
        }
        return toneTolerances.contains { field, tolerance in
            let values = steps.map { $0[keyPath: field] }
            return (values.max() ?? 0) - (values.min() ?? 0) > tolerance
        } ? steps : nil
    }

    static func maximumAngle(_ values: [SIMD2<Float>]) -> Double {
        guard values.count >= 2 else { return 0 }
        var maximum = 0.0
        for first in 0..<values.count {
            for second in (first + 1)..<values.count {
                maximum = max(maximum, angle(values[first], values[second]))
            }
        }
        return maximum
    }
}
