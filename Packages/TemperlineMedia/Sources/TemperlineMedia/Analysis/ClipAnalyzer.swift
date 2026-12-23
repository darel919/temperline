// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineAnalysis
import TemperlineMPEG

public struct ClipAnalysis: Sendable, Equatable, Codable {
    public var info: ClipInfo
    public var colour: ColourPlan
    public var fieldOrderConfidence: Double
}

private struct Sample {
    var time: Double
    var frame: VideoFrame
}

public enum ClipAnalyzer {
    private static let fieldPositions = 6
    private static let framesPerFieldPosition = 6
    private static let shotStep = 2.0
    private static let maximumSamples = 240

    public static func inspect(_ url: URL) throws -> (file: MediaFile, info: ClipInfo, confidence: Double) {
        let file = try MediaFile(url: url)
        var info = file.info
        var frames: [VideoFrame] = []
        for index in 0..<fieldPositions {
            let position = info.duration.seconds * Double(index) / Double(fieldPositions)
            frames += try read(file.video(from: Rational(Int64(position * 90_000), 90_000)), count: framesPerFieldPosition)
        }
        let flag = info.scan == .progressive ? nil : info.scan == .topFirst
        let order = FieldOrderDetector.detect(frames: frames, streamTopFieldFirst: flag)
        info.scan = order.scan
        info.scanSource = order.source
        return (file, info, order.confidence)
    }

    public static func analyse(_ url: URL) async throws -> ClipAnalysis {
        let inspected = try inspect(url)
        let colour = try await plan(inspected.file)
        return ClipAnalysis(info: inspected.info, colour: colour, fieldOrderConfidence: inspected.confidence)
    }

    private static func read(_ reader: VideoReader, count: Int) throws -> [VideoFrame] {
        var reader = reader
        var frames: [VideoFrame] = []
        while frames.count < count, let frame = try reader.next() { frames.append(frame) }
        return frames
    }

    private static func plan(_ file: MediaFile) async throws -> ColourPlan {
        let duration = file.info.duration.seconds
        let step = max(shotStep, duration / Double(maximumSamples))
        var samples: [Sample] = []
        for index in 0..<max(1, Int((duration / step).rounded(.up))) {
            try Task.checkCancellation()
            let time = Double(index) * step
            var reader = file.video(from: Rational(Int64(time * 90_000), 90_000))
            if let frame = try reader.next() { samples.append(Sample(time: time, frame: frame)) }
        }
        return try await plan(samples, of: file, duration: duration)
    }

    private static func plan(_ samples: [Sample], of file: MediaFile, duration: Double) async throws -> ColourPlan {
        let representatives = samples.map(\.frame)
        let ranges = SceneCutDetector.shots(frames: representatives)
        var statistics: [ShotStatistics] = []
        for range in ranges {
            try Task.checkCancellation()
            let frames = Array(representatives[range])
            let stride = max(1, frames.count / 4)
            let probes = Swift.stride(from: 0, to: frames.count, by: stride).prefix(4).map { frames[$0] }
            let hints = await SceneRecognizer.hints(for: probes)
            statistics.append(ShotMeasurer.measure(frames: frames, scene: hints))
        }
        let corrections = ColourDecider.corrections(for: statistics)
        let boundaries = try ranges.map { range in
            guard range.lowerBound > 0 else { return ShotBoundary(start: samples[0].time, continuous: false) }
            return try ShotBoundary.between(
                samples[range.lowerBound - 1].time, and: samples[range.lowerBound].time, in: file)
        }
        let shots = zip(boundaries, corrections).enumerated().map { index, pair in
            let end = index + 1 < boundaries.count ? boundaries[index + 1].start : duration
            return PlannedShot(
                start: pair.0.start, duration: max(end - pair.0.start, 0.04), correction: pair.1,
                continuous: pair.0.continuous)
        }
        return ColourPlan(shots: shots)
    }
}
