// SPDX-License-Identifier: AGPL-3.0-only

struct BlockVector: Equatable {
    var position: SIMD2<Float>
    var motion: SIMD2<Float>
}

enum BlockMatcher {
    private static let block = 24
    private static let reach = 10
    private static let columns = 6
    private static let rows = 5
    private static let minimumTexture = 3

    static func vectors(from previous: MotionThumbnail, to current: MotionThumbnail) -> [BlockVector] {
        let spanX = previous.width - block - 2 * reach
        let spanY = previous.height - block - 2 * reach
        guard previous.width == current.width, previous.height == current.height, spanX > 0, spanY > 0 else {
            return []
        }
        var found: [BlockVector] = []
        previous.samples.withUnsafeBufferPointer { first in
            current.samples.withUnsafeBufferPointer { second in
                for row in 0..<rows {
                    for column in 0..<columns {
                        let x = reach + spanX * column / (columns - 1)
                        let y = reach + spanY * row / (rows - 1)
                        let origin = y * previous.width + x
                        guard isTextured(first, origin: origin, width: previous.width),
                            let shift = shift(first, second, origin: origin, width: previous.width)
                        else { continue }
                        let centre = SIMD2(Float(x), Float(y)) + Float(block) / 2
                        found.append(BlockVector(position: centre, motion: shift))
                    }
                }
            }
        }
        return found
    }

    private static func isTextured(_ image: UnsafeBufferPointer<UInt8>, origin: Int, width: Int) -> Bool {
        var total = 0
        var count = 0
        for y in stride(from: 0, to: block - 2, by: 2) {
            for x in stride(from: 0, to: block - 2, by: 2) {
                let index = origin + y * width + x
                let value = Int(image[index])
                total += abs(value - Int(image[index + 2])) + abs(value - Int(image[index + 2 * width]))
                count += 1
            }
        }
        return total >= minimumTexture * count
    }

    private static func difference(
        _ first: UnsafeBufferPointer<UInt8>, _ second: UnsafeBufferPointer<UInt8>,
        origin: Int, target: Int, width: Int, step: Int
    ) -> Int {
        var total = 0
        for y in stride(from: 0, to: block, by: step) {
            let a = origin + y * width
            let b = target + y * width
            for x in stride(from: 0, to: block, by: step) {
                total &+= abs(Int(first[a + x]) - Int(second[b + x]))
            }
        }
        return total
    }

    private static func shift(
        _ first: UnsafeBufferPointer<UInt8>, _ second: UnsafeBufferPointer<UInt8>, origin: Int, width: Int
    ) -> SIMD2<Float>? {
        func cost(_ x: Int, _ y: Int, step: Int) -> Int {
            difference(first, second, origin: origin, target: origin + y * width + x, width: width, step: step)
        }
        var best = (x: 0, y: 0, cost: cost(0, 0, step: 2))
        for y in stride(from: -reach, through: reach, by: 2) {
            for x in stride(from: -reach, through: reach, by: 2) {
                let value = cost(x, y, step: 2)
                if value < best.cost { best = (x, y, value) }
            }
        }
        let coarse = best
        guard abs(coarse.x) < reach, abs(coarse.y) < reach else { return nil }
        best.cost = cost(coarse.x, coarse.y, step: 1)
        for y in (coarse.y - 1)...(coarse.y + 1) {
            for x in (coarse.x - 1)...(coarse.x + 1) {
                let value = cost(x, y, step: 1)
                if value < best.cost { best = (x, y, value) }
            }
        }
        guard abs(best.x) < reach, abs(best.y) < reach,
            isTextured(second, origin: origin + best.y * width + best.x, width: width)
        else { return nil }
        let horizontal = refinement(cost(best.x - 1, best.y, step: 1), best.cost, cost(best.x + 1, best.y, step: 1))
        let vertical = refinement(cost(best.x, best.y - 1, step: 1), best.cost, cost(best.x, best.y + 1, step: 1))
        return SIMD2(Float(best.x) + horizontal, Float(best.y) + vertical)
    }

    private static func refinement(_ before: Int, _ centre: Int, _ after: Int) -> Float {
        let curve = before - 2 * centre + after
        guard curve > 0 else { return 0 }
        return min(max(Float(before - after) / Float(2 * curve), -0.5), 0.5)
    }
}
