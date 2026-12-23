// SPDX-License-Identifier: AGPL-3.0-only

extension ShotCorrection {
    public static let minimumBlend: Double = 2

    public func values(at time: Double, duration: Double) -> ColourValues {
        guard steps.count > 1, duration > 0 else { return primary }
        let section = duration / Double(steps.count)
        let blend = min(Self.minimumBlend, section)
        var result = primary
        for index in 1..<steps.count {
            let lower = section * Double(index) - blend / 2
            if time <= lower { break }
            result = result.blended(with: steps[index], amount: Self.smooth((time - lower) / blend))
        }
        return result
    }

    public static func smooth(_ share: Double) -> Float {
        let t = min(max(share, 0), 1)
        return Float(t * t * (3 - 2 * t))
    }
}
