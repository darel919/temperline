// SPDX-License-Identifier: AGPL-3.0-only

extension ShotCorrection {
    public static let minimumBlend: Double = 2

    public func values(at time: Double, duration: Double) -> ColourValues {
        guard steps.count > 1, duration > 0 else { return primary }
        let positions = (0..<steps.count).map { Double($0) / Double(steps.count - 1) * duration }
        guard let first = positions.first, let last = positions.last else { return primary }
        if time <= first { return steps[0] }
        if time >= last { return steps[steps.count - 1] }
        for index in 0..<(steps.count - 1) where time >= positions[index] && time < positions[index + 1] {
            let start = positions[index]
            let blend = min(Self.minimumBlend, positions[index + 1] - start)
            let t = blend > 0 ? min(max((time - start) / blend, 0), 1) : 1
            return steps[index].blended(with: steps[index + 1], amount: Float(smooth(t)))
        }
        return primary
    }

    private func smooth(_ t: Double) -> Double {
        t * t * (3 - 2 * t)
    }
}
