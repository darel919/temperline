// SPDX-License-Identifier: AGPL-3.0-only

import simd

enum DirectAligner {
    private static let iterations = 8
    private static let border = 6
    private static let tolerance: Float = 24
    private static let converged: Float = 0.01

    private struct Normal {
        var matrix = simd_float3x3()
        var gradient = SIMD3<Float>.zero
    }

    static func refine(
        _ initial: RigidMotion, from previous: MotionThumbnail, to current: MotionThumbnail,
        sourceSize: SIMD2<Float>, pixelAspect: Float
    ) -> RigidMotion {
        var motion = initial
        for _ in 0..<iterations {
            let normal = accumulate(motion, previous, current, sourceSize, pixelAspect)
            guard abs(normal.matrix.determinant) > 1e-6 else { break }
            let step = -(normal.matrix.inverse * normal.gradient)
            guard step.x.isFinite, step.y.isFinite, step.z.isFinite else { break }
            motion.shift += SIMD2(step.x, step.y)
            motion.angle += step.z
            if abs(step.x) + abs(step.y) < converged { break }
        }
        return motion
    }

    private static func accumulate(
        _ motion: RigidMotion, _ previous: MotionThumbnail, _ current: MotionThumbnail,
        _ sourceSize: SIMD2<Float>, _ pixelAspect: Float
    ) -> Normal {
        let scale = Float(MotionThumbnail.reduction)
        let aspect = SIMD2(pixelAspect, 1)
        let centre = sourceSize / 2
        var normal = Normal()
        previous.samples.withUnsafeBufferPointer { first in
            current.samples.withUnsafeBufferPointer { second in
                let width = current.width
                for row in stride(from: border, to: previous.height - border, by: 2) {
                    for column in stride(from: border, to: previous.width - border, by: 2) {
                        let source = SIMD2(Float(column), Float(row)) * scale + previous.origin
                        let position = (source - centre) * aspect
                        let moved = source + motion.motion(at: position) / aspect
                        let target = (moved - current.origin) / scale
                        guard target.x >= 1, target.y >= 1,
                            target.x < Float(width - 2), target.y < Float(current.height - 2)
                        else { continue }
                        let x = Int(target.x)
                        let y = Int(target.y)
                        let fraction = target - SIMD2(Float(x), Float(y))
                        let index = y * width + x
                        func sample(_ offset: Int) -> Float {
                            let top = Float(second[index + offset]) * (1 - fraction.x)
                                + Float(second[index + offset + 1]) * fraction.x
                            let bottom = Float(second[index + offset + width]) * (1 - fraction.x)
                                + Float(second[index + offset + width + 1]) * fraction.x
                            return top * (1 - fraction.y) + bottom * fraction.y
                        }
                        let error = sample(0) - Float(first[row * previous.width + column])
                        let distance = error / tolerance
                        guard abs(distance) < 1 else { continue }
                        let weight = (1 - distance * distance) * (1 - distance * distance)
                        let slope = SIMD2(sample(1) - sample(-1), sample(width) - sample(-width))
                            / (2 * scale) / aspect
                        let jacobian = SIMD3(slope.x, slope.y, slope.y * position.x - slope.x * position.y)
                        let weighted = jacobian * weight
                        normal.matrix.columns.0 += weighted * jacobian.x
                        normal.matrix.columns.1 += weighted * jacobian.y
                        normal.matrix.columns.2 += weighted * jacobian.z
                        normal.gradient += weighted * error
                    }
                }
            }
        }
        return normal
    }
}
