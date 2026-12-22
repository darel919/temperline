// SPDX-License-Identifier: AGPL-3.0-only

struct Timeline {
    static let ticksPerSecond: Int64 = 90_000
    private static let wrap: Int64 = 1 << 33
    private static let maximumStep: Int64 = 3 * ticksPerSecond
    private static let resumeGap: Int64 = ticksPerSecond / 10

    private var offset: Int64 = 0
    private var clock: Int64?

    mutating func advance(clockReference raw: Int64) {
        var value = raw + offset
        if let previous = clock {
            if value < previous - Self.wrap / 2 {
                offset += Self.wrap
                value += Self.wrap
            }
            if value < previous - Self.maximumStep || value > previous + Self.maximumStep {
                offset += previous + Self.resumeGap - value
                value = previous + Self.resumeGap
            }
        }
        clock = value
    }

    func map(_ raw: Int64?) -> Int64? {
        guard let raw else { return nil }
        let value = raw + offset
        guard let clock, value < clock - Self.wrap / 2 else { return value }
        return value + Self.wrap
    }
}
