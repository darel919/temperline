// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

enum InverseDCT {
    private static let basis: [SIMD8<Float>] = (0..<8).map { frequency in
        var row = SIMD8<Float>()
        let scale = frequency == 0 ? (1.0 / 8.0).squareRoot() : 0.5
        for position in 0..<8 {
            row[position] = Float(scale * cos(Double((2 * position + 1) * frequency) * .pi / 16))
        }
        return row
    }

    static func transform(_ values: UnsafeMutablePointer<Int32>, rowMask: Int) {
        basis.withUnsafeBufferPointer { basis in
            withUnsafeTemporaryAllocation(of: SIMD8<Float>.self, capacity: 8) { rows in
                for row in 0..<8 where rowMask & (1 << row) != 0 {
                    var sum = SIMD8<Float>.zero
                    for frequency in 0..<8 where values[row * 8 + frequency] != 0 {
                        sum += basis[frequency] * Float(values[row * 8 + frequency])
                    }
                    rows.initializeElement(at: row, to: sum)
                }
                for line in 0..<8 {
                    var sum = SIMD8<Float>.zero
                    for row in 0..<8 where rowMask & (1 << row) != 0 {
                        sum += rows[row] * basis[row][line]
                    }
                    store(sum, into: values + line * 8)
                }
            }
        }
    }

    private static func store(_ sum: SIMD8<Float>, into values: UnsafeMutablePointer<Int32>) {
        let rounded = SIMD8<Int32>(sum.rounded(.toNearestOrAwayFromZero))
        let clamped = rounded.clamped(lowerBound: .init(repeating: -256), upperBound: .init(repeating: 255))
        for column in 0..<8 {
            values[column] = clamped[column]
        }
    }
}
