// SPDX-License-Identifier: AGPL-3.0-only

import TemperlineMPEG

struct SceneCutGate {
    private static let cell = 16
    private static let threshold = 26.0
    private var previous: [Double] = []

    mutating func isCut(_ luma: Plane, parity: Int) -> Bool {
        let current = thumbnail(luma, parity: parity)
        defer { previous = current }
        guard previous.count == current.count, !current.isEmpty else { return false }
        var sum = 0.0
        for (a, b) in zip(previous, current) { sum += abs(a - b) }
        return sum / Double(current.count) > Self.threshold
    }

    private func thumbnail(_ luma: Plane, parity: Int) -> [Double] {
        let columns = luma.width / Self.cell
        let rows = luma.height / Self.cell
        var result = [Double](repeating: 0, count: columns * rows)
        luma.samples.withUnsafeBufferPointer { samples in
            for row in 0..<rows {
                for column in 0..<columns {
                    var total = 0
                    for y in stride(from: row * Self.cell + parity, to: (row + 1) * Self.cell, by: 2) {
                        let start = y * luma.width + column * Self.cell
                        for x in stride(from: start, to: start + Self.cell, by: 2) { total += Int(samples[x]) }
                    }
                    result[row * columns + column] = Double(total) / Double(Self.cell * Self.cell / 4)
                }
            }
        }
        return result
    }
}
