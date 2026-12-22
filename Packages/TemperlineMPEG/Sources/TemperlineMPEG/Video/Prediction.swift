// SPDX-License-Identifier: AGPL-3.0-only

struct Region {
    var x: Int
    var y: Int
    var width: Int
    var height: Int
}

struct MotionVector: Equatable {
    var x = 0
    var y = 0

    var chroma: MotionVector { MotionVector(x: x / 2, y: y / 2) }
}

enum Prediction {
    static func apply(
        _ destination: PlaneView, from reference: PlaneView, region: Region, vector: MotionVector, average: Bool
    ) {
        let halfX = min(max(region.x * 2 + vector.x, 0), (reference.width - region.width) * 2)
        let halfY = min(max(region.y * 2 + vector.y, 0), (reference.height - region.height) * 2)
        let right = halfX & 1
        let down = (halfY & 1) * reference.stride
        var source = reference.base + (halfY >> 1) * reference.stride + (halfX >> 1)
        var target = destination.base + region.y * destination.stride + region.x
        for _ in 0..<region.height {
            row(target, source, count: region.width, right: right, down: down, average: average)
            source += reference.stride
            target += destination.stride
        }
    }

    @inline(__always)
    private static func row(
        _ target: UnsafeMutablePointer<UInt8>, _ source: UnsafeMutablePointer<UInt8>,
        count: Int, right: Int, down: Int, average: Bool
    ) {
        var column = 0
        while column + 8 <= count {
            var value = load(source + column)
            if right != 0 && down != 0 {
                let sum = value &+ load(source + column + 1) &+ load(source + column + down)
                value = (sum &+ load(source + column + down + 1) &+ 2) &>> 2
            } else if right != 0 || down != 0 {
                value = (value &+ load(source + column + right + down) &+ 1) &>> 1
            }
            if average {
                value = (value &+ load(target + column) &+ 1) &>> 1
            }
            UnsafeMutableRawPointer(target + column)
                .storeBytes(of: SIMD8<UInt8>(truncatingIfNeeded: value), as: SIMD8<UInt8>.self)
            column += 8
        }
    }

    @inline(__always)
    private static func load(_ pointer: UnsafeMutablePointer<UInt8>) -> SIMD8<UInt16> {
        SIMD8<UInt16>(truncatingIfNeeded: UnsafeRawPointer(pointer).loadUnaligned(as: SIMD8<UInt8>.self))
    }
}
