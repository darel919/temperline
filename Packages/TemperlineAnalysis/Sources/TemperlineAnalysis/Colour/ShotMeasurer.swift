// SPDX-License-Identifier: AGPL-3.0-only

import TemperlineMPEG
import simd

public enum ShotMeasurer {
    public static let frameLimit = 32

    public static func measure(frames: [VideoFrame], scene: SceneHints) -> ShotStatistics {
        guard let first = frames.first else { return emptyStatistics(scene) }
        let margins = Margins.detect(in: first.luma)
        let sampled = sampledFrames(frames)
        var total = FrameTally()
        var quarterTallies = [TintTally](repeating: TintTally(), count: 4)
        for (index, frame) in sampled.enumerated() {
            let tally = FrameTally.tally(frame: frame, margins: margins)
            let quarter = min(3, index * 4 / max(sampled.count, 1))
            quarterTallies[quarter].merge(tally.mid)
            total.merge(tally)
        }
        return statistics(total, quarters: quarterTallies, frames: frames, scene: scene)
    }

    static func sampledFrames(_ frames: [VideoFrame]) -> [VideoFrame] {
        guard frames.count > frameLimit else { return frames }
        return (0..<frameLimit).map { index in
            let position = Double(index) * Double(frames.count - 1) / Double(frameLimit - 1)
            return frames[Int(position.rounded())]
        }
    }

    static func emptyStatistics(_ scene: SceneHints) -> ShotStatistics {
        ShotStatistics(
            brightness: BrightnessPercentiles(p0_5: 0, p5: 0, p50: 0, p95: 0, p99_5: 0),
            clippedShare: 0,
            noise: 0,
            colourfulness: 0,
            meanLuma: 0,
            quarterTints: [],
            skinTint: scene.skinTint,
            faceCount: scene.faceCount,
            hasPeople: scene.hasPeople,
            sceneLabels: scene.labels,
            sceneKind: scene.sceneKind,
            isMonochrome: scene.isMonochrome,
            isNightShot: scene.isNightShot,
            frameCount: 0,
            duration: 0
        )
    }

    static func statistics(
        _ total: FrameTally,
        quarters: [TintTally],
        frames: [VideoFrame],
        scene: SceneHints
    ) -> ShotStatistics {
        let colourfulness = total.chromaCount > 0
            ? Float(total.chromaMagnitude / Double(total.chromaCount) / 128)
            : 0
        let meanLuma = total.sampled > 0 ? Float(total.lumaSum / Double(total.sampled) / 255) : 0
        let clippedShare = total.sampled > 0 ? Float(total.clipped) / Float(total.sampled) : 0
        let midTint = total.mid.average
        return ShotStatistics(
            brightness: percentiles(total.lumaHistogram),
            clippedShare: clippedShare,
            noise: noiseLevel(total.gradientHistogram),
            colourfulness: colourfulness,
            meanLuma: meanLuma,
            shadowTint: total.shadow.average,
            midTint: midTint,
            highlightTint: total.highlight.average,
            quarterTints: quarters.map { $0.count > 0 ? $0.average : midTint },
            skinTint: scene.skinTint,
            faceCount: scene.faceCount,
            hasPeople: scene.hasPeople,
            sceneLabels: scene.labels,
            sceneKind: scene.sceneKind,
            isMonochrome: scene.isMonochrome || colourfulness < 0.02,
            isNightShot: scene.isNightShot,
            frameCount: frames.count,
            duration: duration(frames)
        )
    }

    static func percentiles(_ histogram: [Int]) -> BrightnessPercentiles {
        BrightnessPercentiles(
            p0_5: percentile(0.005, histogram),
            p5: percentile(0.05, histogram),
            p50: percentile(0.5, histogram),
            p95: percentile(0.95, histogram),
            p99_5: percentile(0.995, histogram)
        )
    }

    static func percentile(_ fraction: Double, _ histogram: [Int]) -> Float {
        let total = histogram.reduce(0, +)
        guard total > 0 else { return 0 }
        let target = fraction * Double(total)
        var cumulative = 0
        for (value, count) in histogram.enumerated() {
            cumulative += count
            if Double(cumulative) >= target { return Float(value) / 255 }
        }
        return 1
    }

    static func noiseLevel(_ histogram: [Int]) -> Float {
        let total = histogram.reduce(0, +)
        guard total > 0 else { return 0 }
        var cumulative = 0
        var median = 0
        for (value, count) in histogram.enumerated() {
            cumulative += count
            if Double(cumulative) >= Double(total) / 2 {
                median = value
                break
            }
        }
        let limit = max(median, 1)
        var sum = 0.0
        var count = 0
        for value in 0...limit {
            sum += Double(value * histogram[value])
            count += histogram[value]
        }
        guard count > 0 else { return 0 }
        return Float(sum / Double(count) / 255)
    }

    static func duration(_ frames: [VideoFrame]) -> Double {
        guard let first = frames.first, let last = frames.last, frames.count > 1 else { return 0 }
        return (last.presentationTime - first.presentationTime).seconds
    }
}
