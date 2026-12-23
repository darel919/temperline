// SPDX-License-Identifier: AGPL-3.0-only

import TemperlineMPEG

public struct CameraPath: Sendable, Equatable {
    public private(set) var times: [Double] = []
    private(set) var x: [Float] = []
    private(set) var y: [Float] = []
    private(set) var angle: [Float] = []
    private(set) var support: [Float] = []
    private var recent: [MotionThumbnail] = []
    private var unmeasured: Set<Int> = []
    private let pixelAspect: Float

    public init(pixelAspect: Float) {
        self.pixelAspect = pixelAspect
    }

    public static func == (left: CameraPath, right: CameraPath) -> Bool {
        left.times == right.times && left.x == right.x && left.y == right.y && left.angle == right.angle
            && left.support == right.support
    }

    public struct Field: Sendable {
        public var luma: Plane
        public var parity: Int?
        public var time: Double

        public init(luma: Plane, parity: Int?, time: Double) {
            self.luma = luma
            self.parity = parity
            self.time = time
        }
    }

    private struct Step: Sendable {
        var index: Int
        var motions: [RigidMotion?]
    }

    public mutating func add(_ fields: [Field]) async {
        guard let size = fields.first.map({ SIMD2(Float($0.luma.width), Float($0.luma.height)) }) else { return }
        let carried = recent.count
        let images = recent + fields.map { MotionThumbnail(luma: $0.luma, parity: $0.parity) }
        let aspect = pixelAspect
        let steps = await withTaskGroup(of: Step.self) { group in
            for index in carried..<images.count {
                group.addTask {
                    let earlier = images[max(index - 2, 0)..<index].reversed()
                    let motions = earlier.map {
                        Self.motion(from: $0, to: images[index], size: size, pixelAspect: aspect)
                    }
                    return Step(index: index - carried, motions: motions)
                }
            }
            return await group.reduce(into: [Step]()) { $0.append($1) }
        }
        for step in steps.sorted(by: { $0.index < $1.index }) {
            append(step.motions, size: size, time: fields[step.index].time)
        }
        recent = Array(images.suffix(2))
    }

    mutating func append(_ motions: [RigidMotion?], size: SIMD2<Float>, time: Double) {
        let extent = size * SIMD2(pixelAspect, 1)
        let measured = motions.enumerated().compactMap { age, motion -> (index: Int, position: SIMD3<Float>)? in
            guard let motion else { return nil }
            let index = times.count - 1 - age
            let step = SIMD3(motion.shift.x / extent.x, motion.shift.y / extent.y, motion.angle)
            return (index, SIMD3(x[index], y[index], angle[index]) + step)
        }
        let trusted = measured.filter { !unmeasured.contains($0.index) }
        let used = trusted.isEmpty ? Array(measured.prefix(1)) : trusted
        let position = used.isEmpty
            ? continuedPosition()
            : used.reduce(SIMD3<Float>.zero) { $0 + $1.position } / Float(used.count)
        if used.isEmpty { unmeasured.insert(times.count) }
        let measurable = motions.compactMap { $0?.support }.max()
        support.append(measurable ?? (times.isEmpty ? 1 : 0))
        times.append(time)
        x.append(position.x)
        y.append(position.y)
        angle.append(position.z)
        if !trusted.isEmpty { bridgeGap() }
    }

    private func continuedPosition() -> SIMD3<Float> {
        let previous = times.indices.suffix(2).map { SIMD3(x[$0], y[$0], angle[$0]) }
        guard let last = previous.last, let first = previous.first else { return .zero }
        return 2 * last - first
    }

    private mutating func bridgeGap() {
        let end = times.count - 1
        var start = end - 1
        while start > 0, unmeasured.contains(start) { start -= 1 }
        guard start >= 0, end - start > 1 else { return }
        for index in (start + 1)..<end {
            let share = Float(index - start) / Float(end - start)
            x[index] = x[start] + (x[end] - x[start]) * share
            y[index] = y[start] + (y[end] - y[start]) * share
            angle[index] = angle[start] + (angle[end] - angle[start]) * share
        }
    }

    private static func motion(
        from before: MotionThumbnail, to after: MotionThumbnail, size: SIMD2<Float>, pixelAspect: Float
    ) -> RigidMotion? {
        let scale = Float(MotionThumbnail.reduction)
        let aspect = SIMD2(pixelAspect, 1)
        let offset = after.origin - before.origin
        let vectors = BlockMatcher.vectors(from: before, to: after).map { vector in
            let position = (vector.position * scale + before.origin - size / 2) * aspect
            let motion = (vector.motion * scale + offset) * aspect
            return BlockVector(position: position, motion: motion)
        }
        return RigidMotion.fit(vectors).map {
            DirectAligner.refine($0, from: before, to: after, sourceSize: size, pixelAspect: pixelAspect)
        }
    }
}
