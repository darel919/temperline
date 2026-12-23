// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import simd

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
                    let input = SIMD8<Float>(UnsafeRawPointer(values + row * 8).loadUnaligned(as: SIMD8<Int32>.self))
                    var sum = basis[0] * input[0]
                    for frequency in 1..<8 {
                        sum += basis[frequency] * input[frequency]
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
        let rounded = sum.rounded(.toNearestOrAwayFromZero)
        let clamped = simd_clamp(rounded, SIMD8<Float>(repeating: -256), SIMD8<Float>(repeating: 255))
        UnsafeMutableRawPointer(values).storeBytes(of: simd_int(clamped), toByteOffset: 0, as: SIMD8<Int32>.self)
    }
}
