// SPDX-License-Identifier: AGPL-3.0-only

import AVFoundation
import Foundation
import TemperlineAnalysis
import TemperlineEngine
import TemperlineMedia
import TemperlineMPEG

enum Bench {
    enum Stage: String {
        case decode
        case filter
        case encode
        case job
    }

    private static let heldFrames = 100
    private static let filteredFrames = 750
    private static let encodedFrames = 3000

    static func run(_ stage: Stage, clip: URL, folder: URL, remaster: Bool) async throws {
        switch stage {
        case .decode: try decode(clip)
        case .filter: try filter(clip, remaster: remaster)
        case .encode: try await encode(clip, into: folder)
        case .job: try await job(clip, into: folder, remaster: remaster)
        }
    }

    private static func report(_ stage: Stage, frames: Int, seconds: Double) {
        print(String(format: "%@ %d frames %.2f s %.0f fps", stage.rawValue, frames, seconds, Double(frames) / seconds))
    }

    private static func measure(_ work: () throws -> Int) rethrows -> (frames: Int, seconds: Double) {
        let start = ContinuousClock.now
        let frames = try work()
        let elapsed = (ContinuousClock.now - start).components
        return (frames, Double(elapsed.seconds) + Double(elapsed.attoseconds) * 1e-18)
    }

    private static func decode(_ clip: URL) throws {
        let file = try MediaFile(url: clip)
        let result = try measure {
            var reader = file.video()
            var frames = 0
            while try reader.next() != nil { frames += 1 }
            return frames
        }
        report(.decode, frames: result.frames, seconds: result.seconds)
    }

    private static func held(_ clip: URL) throws -> [VideoFrame] {
        var reader = try MediaFile(url: clip).video()
        var frames: [VideoFrame] = []
        while frames.count < heldFrames, let frame = try reader.next() { frames.append(frame) }
        return frames
    }

    private static func makeEngine(remaster: Bool) throws -> VideoEngine {
        try VideoEngine(
            context: MetalContext(),
            configuration: EngineConfiguration(
                source: Raster(width: 720, height: 576), output: Raster(width: 960, height: 720), scan: .topFirst,
                tenBit: true, detail: .natural, remaster: remaster))
    }

    private static func render(
        _ engine: VideoEngine, _ frames: [VideoFrame], count: Int, each: (RenderedFrame) throws -> Void
    ) throws {
        var pending: [RenderedFrame] = []
        for index in 0..<count {
            var frame = frames[index % frames.count]
            frame.presentationTime = Rational(Int64(index), 25)
            pending += try engine.process(frame, framePeriod: Rational(1, 25))
            while pending.count > 3 {
                let done = pending.removeFirst()
                try done.wait()
                try each(done)
            }
        }
        for done in try pending + engine.finish() {
            try done.wait()
            try each(done)
        }
    }

    private static func filter(_ clip: URL, remaster: Bool) throws {
        let frames = try held(clip)
        let engine = try makeEngine(remaster: remaster)
        let result = try measure {
            var rendered = 0
            try render(engine, frames, count: filteredFrames) { _ in rendered += 1 }
            return rendered
        }
        report(.filter, frames: result.frames, seconds: result.seconds)
    }

    private static func encode(_ clip: URL, into folder: URL) async throws {
        var pictures: [CVPixelBuffer] = []
        try render(makeEngine(remaster: false), held(clip), count: 30) { pictures.append($0.pixelBuffer) }
        let url = folder.appending(path: "encode-\(UUID().uuidString).mp4")
        defer { try? FileManager.default.removeItem(at: url) }
        let writer = try AVAssetWriter(outputURL: url, fileType: .mp4)
        let input = AVAssetWriterInput(
            mediaType: .video,
            outputSettings: [
                AVVideoCodecKey: AVVideoCodecType.hevc, AVVideoWidthKey: 960, AVVideoHeightKey: 720,
                AVVideoCompressionPropertiesKey: [AVVideoQualityKey: 0.65],
            ])
        input.expectsMediaDataInRealTime = false
        let adaptor = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: input, sourcePixelBufferAttributes: nil)
        writer.add(input)
        guard writer.startWriting() else { throw ConversionError.writerFailed("bench") }
        writer.startSession(atSourceTime: .zero)
        let start = Date.now
        for index in 0..<encodedFrames {
            while !input.isReadyForMoreMediaData { try await Task.sleep(for: .milliseconds(1)) }
            guard adaptor.append(pictures[index % pictures.count], withPresentationTime: CMTime(value: CMTimeValue(index), timescale: 50))
            else { throw ConversionError.writerFailed("bench") }
        }
        input.markAsFinished()
        await writer.finishWriting()
        report(.encode, frames: encodedFrames, seconds: Date.now.timeIntervalSince(start))
    }

    private static func job(_ clip: URL, into folder: URL, remaster: Bool) async throws {
        let analysis = try await ClipAnalyzer.analyse(clip)
        var settings = ClipSettings.default
        settings.remaster = remaster
        let start = Date.now
        let result = try await ConversionJob(context: MetalContext()).run(
            ConversionRequest(sources: [clip], outputDirectory: folder, clip: settings, analysis: analysis))
        report(.job, frames: result.frames, seconds: Date.now.timeIntervalSince(start))
        try FileManager.default.removeItem(at: result.output)
    }
}
