// SPDX-License-Identifier: AGPL-3.0-only

import TemperlineMPEG
import simd

struct Margins: Equatable {
    var top: Int
    var bottom: Int
    var left: Int
    var right: Int

    static let zero = Margins(top: 0, bottom: 0, left: 0, right: 0)

    static func detect(in plane: Plane) -> Margins {
        let detected = borders(in: plane)
        let inset = Margins(
            top: plane.height / 50,
            bottom: plane.height / 50,
            left: plane.width / 50,
            right: plane.width / 50
        )
        return Margins(
            top: max(detected.top, inset.top),
            bottom: max(detected.bottom, inset.bottom),
            left: max(detected.left, inset.left),
            right: max(detected.right, inset.right)
        )
    }

    static func borders(in plane: Plane) -> Margins {
        let verticalCap = plane.height / 4
        let horizontalCap = plane.width / 4
        var top = 0
        while top < verticalCap, isDarkRow(top, plane) { top += 1 }
        var bottom = 0
        while bottom < verticalCap, isDarkRow(plane.height - 1 - bottom, plane) { bottom += 1 }
        var left = 0
        while left < horizontalCap, isDarkColumn(left, plane) { left += 1 }
        var right = 0
        while right < horizontalCap, isDarkColumn(plane.width - 1 - right, plane) { right += 1 }
        return Margins(top: top, bottom: bottom, left: left, right: right)
    }

    private static func isDarkRow(_ row: Int, _ plane: Plane) -> Bool {
        var dark = 0
        var total = 0
        var x = 0
        while x < plane.width {
            if plane.samples[row * plane.width + x] < 20 { dark += 1 }
            total += 1
            x += 4
        }
        return total > 0 && dark * 10 >= total * 9
    }

    private static func isDarkColumn(_ column: Int, _ plane: Plane) -> Bool {
        var dark = 0
        var total = 0
        var y = 0
        while y < plane.height {
            if plane.samples[y * plane.width + column] < 20 { dark += 1 }
            total += 1
            y += 4
        }
        return total > 0 && dark * 10 >= total * 9
    }
}

struct TintTally: Equatable {
    var sum: SIMD2<Double> = .zero
    var count = 0

    var average: SIMD2<Float> {
        guard count > 0 else { return .zero }
        let scale = 255 * Double(count)
        return SIMD2(Float(sum.x / scale), Float(sum.y / scale))
    }

    mutating func add(_ value: SIMD2<Double>) {
        sum += value
        count += 1
    }

    mutating func merge(_ other: TintTally) {
        sum += other.sum
        count += other.count
    }
}

struct FrameTally {
    var lumaHistogram = [Int](repeating: 0, count: 256)
    var gradientHistogram = [Int](repeating: 0, count: 256)
    var chromaSum: SIMD2<Double> = .zero
    var chromaMagnitude = 0.0
    var chromaCount = 0
    var lumaSum = 0.0
    var clipped = 0
    var sampled = 0
    var shadow = TintTally()
    var mid = TintTally()
    var highlight = TintTally()

    mutating func merge(_ other: FrameTally) {
        for index in 0..<256 {
            lumaHistogram[index] += other.lumaHistogram[index]
            gradientHistogram[index] += other.gradientHistogram[index]
        }
        chromaSum += other.chromaSum
        chromaMagnitude += other.chromaMagnitude
        chromaCount += other.chromaCount
        lumaSum += other.lumaSum
        clipped += other.clipped
        sampled += other.sampled
        shadow.merge(other.shadow)
        mid.merge(other.mid)
        highlight.merge(other.highlight)
    }

    static func tally(frame: VideoFrame, margins: Margins) -> FrameTally {
        var tally = FrameTally()
        let luma = frame.luma
        guard luma.width > margins.left + margins.right + 2,
              luma.height > margins.top + margins.bottom + 2,
              frame.cb.width > 0, frame.cr.width > 0, frame.cb.height > 0, frame.cr.height > 0
        else { return tally }
        var y = margins.top
        while y < luma.height - margins.bottom {
            var x = margins.left
            while x < luma.width - margins.right {
                tally.sample(frame: frame, x: x, y: y, rightEdge: luma.width - margins.right)
                x += 2
            }
            y += 2
        }
        return tally
    }

    mutating func sample(frame: VideoFrame, x: Int, y: Int, rightEdge: Int) {
        let rowStart = y * frame.luma.width
        let chromaRow = min(y / 2, frame.cb.height - 1) * frame.cb.width
        let value = frame.luma.samples[rowStart + x]
        lumaHistogram[Int(value)] += 1
        lumaSum += Double(value)
        sampled += 1
        if value <= 1 || value >= 254 { clipped += 1 }
        let neighbourX = x + 2 < rightEdge ? x + 2 : x
        gradientHistogram[abs(Int(value) - Int(frame.luma.samples[rowStart + neighbourX]))] += 1
        let chromaX = min(x / 2, frame.cb.width - 1)
        let blue = Double(frame.cb.samples[chromaRow + chromaX]) - 128
        let red = Double(frame.cr.samples[chromaRow + chromaX]) - 128
        let magnitude = (blue * blue + red * red).squareRoot()
        chromaSum += SIMD2(blue, red)
        chromaMagnitude += magnitude
        chromaCount += 1
        if magnitude < 12, value >= 16 {
            let offset = SIMD2(blue, red)
            let level = ToneMath.displayed(Float(value) / 255)
            if level < 1.0 / 3 {
                shadow.add(offset)
            } else if level > 2.0 / 3 {
                highlight.add(offset)
            } else {
                mid.add(offset)
            }
        }
    }
}
