// SPDX-License-Identifier: AGPL-3.0-only

public struct TrimRange: Codable, Sendable, Equatable, Hashable {
    public var start: Double?
    public var end: Double?

    public init(start: Double? = nil, end: Double? = nil) {
        self.start = start
        self.end = end
    }

    public var isEmpty: Bool { start == nil && end == nil }

    public mutating func markIn(at time: Double) {
        start = max(time, 0)
        if let end, end <= time { self.end = nil }
    }

    public mutating func markOut(through time: Double, period: Double) {
        end = max(time, 0) + period
        if let start, start > time { self.start = nil }
    }

    public func bounds(duration: Double) -> ClosedRange<Double> {
        let upper = min(max(end ?? duration, 0), duration)
        return min(max(start ?? 0, 0), upper)...upper
    }
}
