// SPDX-License-Identifier: AGPL-3.0-only

import simd

extension ColourDecider {
    static let driftAngleDegrees = 10.0
    static let driftMagnitude: Float = 0.02
    static let driftPull: Float = 0.8

    static func driftSteps(base: ColourValues, statistics: ShotStatistics) -> [ColourValues] {
        let quarters = statistics.quarterTints
        guard quarters.count >= 2 else { return [base] }
        let mean = ToneMath.average(quarters)
        let spread = maximumAngle(quarters)
        let magnitudeSpread = quarters.map { ToneMath.magnitude($0 - mean) }.max() ?? 0
        guard spread > driftAngleDegrees || magnitudeSpread > driftMagnitude else { return [base] }
        return quarters.prefix(4).map { quarter in
            var step = base
            let delta = (quarter - mean) * driftPull
            step.shadowTint = ToneMath.clampTint(step.shadowTint + delta, limit: ColourLimits.tintMagnitude)
            step.midTint = ToneMath.clampTint(step.midTint + delta, limit: ColourLimits.tintMagnitude)
            step.highlightTint = ToneMath.clampTint(step.highlightTint + delta, limit: ColourLimits.tintMagnitude)
            return step
        }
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
