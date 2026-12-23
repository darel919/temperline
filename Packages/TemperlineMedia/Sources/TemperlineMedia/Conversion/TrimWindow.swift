// SPDX-License-Identifier: AGPL-3.0-only

import TemperlineMPEG

struct TrimWindow: Sendable {
    var start = Rational.zero
    var end: Rational?

    init(_ trim: TrimRange?, total: Rational, period: Rational) {
        guard let trim, !trim.isEmpty else { return }
        let count = max(Int64((total.seconds / period.seconds).rounded()), 1)
        let bounds = trim.bounds(duration: total.seconds)
        let first = min(Int64((bounds.lowerBound / period.seconds).rounded()), count - 1)
        let last = max(Int64((bounds.upperBound / period.seconds).rounded()), first + 1)
        start = period * Rational(first)
        end = last < count ? period * Rational(last) : nil
    }

    func contains(_ time: Rational) -> Bool {
        if start > .zero && time < start { return false }
        if let end { return time < end }
        return true
    }

    func isBefore(_ time: Rational, by margin: Rational) -> Bool {
        start > .zero && time + margin < start
    }

    func isPast(_ time: Rational, by margin: Rational) -> Bool {
        guard let end else { return false }
        return time >= end + margin
    }
}
