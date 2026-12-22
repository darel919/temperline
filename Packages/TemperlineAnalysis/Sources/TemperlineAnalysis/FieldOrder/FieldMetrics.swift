// SPDX-License-Identifier: AGPL-3.0-only

import TemperlineMPEG

struct FieldMetrics: Equatable {
    var a: Double
    var b: Double
    var intra: Double
    var motion: Double

    static func measure(_ first: VideoFrame, _ second: VideoFrame) -> FieldMetrics? {
        let firstLuma = first.luma
        let secondLuma = second.luma
        guard firstLuma.width == secondLuma.width, firstLuma.height == secondLuma.height, firstLuma.height > 2 else {
            return nil
        }
        let width = firstLuma.width
        let height = firstLuma.height
        let topFirst = grid(firstLuma, parity: 0, width: width, height: height)
        let bottomFirst = grid(firstLuma, parity: 1, width: width, height: height)
        let topSecond = grid(secondLuma, parity: 0, width: width, height: height)
        let bottomSecond = grid(secondLuma, parity: 1, width: width, height: height)
        return FieldMetrics(
            a: difference(topFirst, bottomSecond),
            b: difference(bottomFirst, topSecond),
            intra: (difference(topFirst, bottomFirst) + difference(topSecond, bottomSecond)) / 2,
            motion: rawDifference(firstLuma, secondLuma)
        )
    }

    static func rawDifference(_ first: Plane, _ second: Plane) -> Double {
        guard first.width == second.width, first.height == second.height, !first.samples.isEmpty else {
            return .infinity
        }
        var total = 0.0
        for index in first.samples.indices {
            total += Double(abs(Int(first.samples[index]) - Int(second.samples[index])))
        }
        return total / Double(first.samples.count)
    }

    static func grid(_ plane: Plane, parity: Int, width: Int, height: Int) -> [Float] {
        let fieldHeight = (height - parity + 1) / 2
        var field: [Float] = []
        field.reserveCapacity(fieldHeight * width)
        var row = parity
        while row < height {
            let start = row * plane.width
            for column in 0..<width {
                field.append(Float(plane.samples[start + column]))
            }
            row += 2
        }
        var grid = [Float](repeating: 0, count: width * height)
        for row in 0..<height {
            let position = (Float(row) - Float(parity)) / 2
            let lower = Int(position.rounded(.down))
            let upper = min(max(lower + 1, 0), fieldHeight - 1)
            let clampedLower = min(max(lower, 0), fieldHeight - 1)
            let fraction = position - Float(lower)
            for column in 0..<width {
                let low = field[clampedLower * width + column]
                let high = field[upper * width + column]
                grid[row * width + column] = low + (high - low) * fraction
            }
        }
        return grid
    }

    static func difference(_ first: [Float], _ second: [Float]) -> Double {
        guard first.count == second.count, !first.isEmpty else { return .infinity }
        var total = 0.0
        for index in first.indices {
            total += Double(abs(first[index] - second[index]))
        }
        return total / Double(first.count)
    }
}
