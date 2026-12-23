// SPDX-License-Identifier: AGPL-3.0-only

struct RigidMotion: Equatable {
    var shift: SIMD2<Float> = .zero
    var angle: Float = 0
    var support: Float = 1

    private static let minimumInliers = 6

    static func fit(_ vectors: [BlockVector]) -> RigidMotion? {
        guard vectors.count >= minimumInliers else { return nil }
        var motion = RigidMotion(shift: SIMD2(median(vectors.map(\.motion.x)), median(vectors.map(\.motion.y))))
        var inliers = 0
        for tolerance: Float in [16, 10, 6, 4, 3, 3] {
            let weights = vectors.map { vector in
                let error = vector.motion - motion.motion(at: vector.position)
                let distance = (error.x * error.x + error.y * error.y).squareRoot() / tolerance
                return distance < 1 ? (1 - distance * distance) * (1 - distance * distance) : 0
            }
            inliers = weights.count { $0 > 0 }
            guard inliers >= minimumInliers else { return nil }
            motion = solve(vectors, weights: weights)
        }
        motion.support = Float(inliers) / Float(vectors.count)
        return motion
    }

    func motion(at position: SIMD2<Float>) -> SIMD2<Float> {
        shift + angle * SIMD2(-position.y, position.x)
    }

    private static func solve(_ vectors: [BlockVector], weights: [Float]) -> RigidMotion {
        let total = weights.reduce(0, +)
        var centre = SIMD2<Float>.zero
        var mean = SIMD2<Float>.zero
        for (vector, weight) in zip(vectors, weights) {
            centre += vector.position * (weight / total)
            mean += vector.motion * (weight / total)
        }
        var cross: Float = 0
        var spread: Float = 0
        for (vector, weight) in zip(vectors, weights) {
            let position = vector.position - centre
            let motion = vector.motion - mean
            cross += weight * (position.x * motion.y - position.y * motion.x)
            spread += weight * (position.x * position.x + position.y * position.y)
        }
        let angle = spread > 0 ? cross / spread : 0
        return RigidMotion(shift: mean - angle * SIMD2(-centre.y, centre.x), angle: angle)
    }

    private static func median(_ values: [Float]) -> Float {
        let sorted = values.sorted()
        return sorted[sorted.count / 2]
    }
}
