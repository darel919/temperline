// SPDX-License-Identifier: AGPL-3.0-only

enum SupportGate {
    private static let window: Float = 0.25

    static func weights(_ support: [Float], rate: Double) -> [Float] {
        let reach = Int((Double(window) * rate).rounded())
        var totals: [Float] = [0]
        totals.reserveCapacity(support.count + 1)
        for value in support {
            totals.append(totals[totals.count - 1] + ramp(value, from: 0.35, to: 0.6))
        }
        return support.indices.map { index in
            let low = max(index - reach, 0)
            let high = min(index + reach + 1, support.count)
            return ramp((totals[high] - totals[low]) / Float(high - low), from: 0.3, to: 0.7)
        }
    }

    private static func ramp(_ value: Float, from low: Float, to high: Float) -> Float {
        let share = min(max((value - low) / (high - low), 0), 1)
        return share * share * (3 - 2 * share)
    }
}
