// SPDX-License-Identifier: AGPL-3.0-only

public struct StabilisationPlan: Sendable, Equatable {
    private let times: [Double]
    private let corrections: [FrameCorrection]

    public static let off = StabilisationPlan(times: [], corrections: [])

    private static let fullStrength: Float = 0.3
    private static let shiftShare: Float = 0.8
    private static let angleShare: Float = 0.4

    private init(times: [Double], corrections: [FrameCorrection]) {
        self.times = times
        self.corrections = corrections
    }

    public init(path: CameraPath, strength: Double, displayAspect: Float) {
        let amount = Float(min(max(strength / 100, 0), 1)) * Self.fullStrength
        guard amount > 0, path.times.count > 1, let first = path.times.first, let last = path.times.last,
            last > first
        else {
            self = .off
            return
        }
        let zoom = 1 + 0.01 + 0.09 * amount
        let margin = (zoom - 1) / (2 * zoom)
        let rate = Double(path.times.count - 1) / (last - first)
        let smoother = PathSmoother(count: path.times.count, radius: max(1, (0.06 + 0.4 * Double(amount)) * rate))
        let weights = SupportGate.weights(path.support, rate: rate)
        func offsets(_ values: [Float], _ limit: Float) -> [Float] {
            let smoothed = smoother.smooth(values, within: limit)
            return values.indices.map { (smoothed[$0] - values[$0]) * weights[$0] }
        }
        let x = offsets(path.x, margin * Self.shiftShare)
        let y = offsets(path.y, margin * Self.shiftShare)
        let angle = offsets(path.angle, margin * Self.angleShare / displayAspect)
        times = path.times
        corrections = x.indices.map { FrameCorrection(x: x[$0], y: y[$0], angle: angle[$0], zoom: zoom) }
    }

    public func correction(at time: Double) -> FrameCorrection? {
        guard !times.isEmpty else { return nil }
        var low = 0
        var high = times.count - 1
        while low < high {
            let middle = (low + high) / 2
            if times[middle] < time { low = middle + 1 } else { high = middle }
        }
        if low > 0, time - times[low - 1] < times[low] - time { low -= 1 }
        return corrections[low]
    }
}
