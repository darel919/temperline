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
        var quarterTallies = [FrameTally](repeating: FrameTally(), count: ColourDecider.sectionCount)
        for (index, frame) in sampled.enumerated() {
            let tally = FrameTally.tally(frame: frame, margins: margins)
            let quarter = min(quarterTallies.count - 1, index * quarterTallies.count / max(sampled.count, 1))
            quarterTallies[quarter].merge(tally)
            total.merge(tally)
        }
        let sections = sampled.count >= quarterTallies.count ? quarterTallies.map(tone) : []
        var result = statistics(total, quarters: quarterTallies.map(\.mid), frames: frames, scene: scene)
        result.sections = sections
        return result
    }

    static func tone(_ tally: FrameTally) -> ToneStatistics {
        ToneStatistics(
            brightness: percentiles(tally.lumaHistogram),
            clippedShare: tally.sampled > 0 ? Float(tally.clipped) / Float(tally.sampled) : 0,
            noise: noiseLevel(tally.gradientHistogram),
            colourfulness: tally.chromaCount > 0
                ? Float(tally.chromaMagnitude / Double(tally.chromaCount) / 128) : 0,
            meanLuma: tally.sampled > 0 ? Float(tally.lumaSum / Double(tally.sampled) / 255) : 0)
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
        let measured = tone(total)
        let midTint = total.mid.average
        return ShotStatistics(
            brightness: measured.brightness,
            clippedShare: measured.clippedShare,
            noise: measured.noise,
            colourfulness: measured.colourfulness,
            meanLuma: measured.meanLuma,
            shadowTint: total.shadow.average,
            midTint: midTint,
            highlightTint: total.highlight.average,
            quarterTints: quarters.map { $0.count > 0 ? $0.average : midTint },
            skinTint: scene.skinTint,
            faceCount: scene.faceCount,
            hasPeople: scene.hasPeople,
            sceneLabels: scene.labels,
            sceneKind: scene.sceneKind,
            isMonochrome: scene.isMonochrome || measured.colourfulness < 0.02,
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
