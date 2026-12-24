// SPDX-License-Identifier: AGPL-3.0-only

import AVFoundation
import Foundation
import TemperlineMedia
import TemperlineRust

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

    private static func reader(_ clip: URL) throws -> RustVideoReader {
        try RustVideoReader(data: Data(contentsOf: clip, options: .alwaysMapped), position: 0, origin: nil)
    }

    private static func decode(_ clip: URL) throws {
        let pictures = try reader(clip)
        let result = try measure {
            var frames = 0
            while try pictures.next() != nil { frames += 1 }
            return frames
        }
        report(.decode, frames: result.frames, seconds: result.seconds)
    }

    private static func held(_ clip: URL) throws -> [RustPicture] {
        let pictures = try reader(clip)
        var frames: [RustPicture] = []
        while frames.count < heldFrames, let frame = try pictures.next() { frames.append(frame) }
        guard !frames.isEmpty else { throw ToolError.badInput(clip.path) }
        return frames
    }

    private static func makeRenderer(remaster: Bool) throws -> Renderer {
        try Renderer(
            RustConfiguration(
                sourceWidth: 720, sourceHeight: 576, outputWidth: 960, outputHeight: 720, scan: .topFirst,
                detail: .natural, tenBit: true, draft: false, remaster: remaster))
    }

    private static func render(
        _ renderer: Renderer, _ frames: [RustPicture], count: Int, each: (CVPixelBuffer) -> Void
    ) throws {
        for index in 0..<count {
            let frame = frames[index % frames.count]
            try renderer.process(
                luma: frame.luma, cb: frame.cb, cr: frame.cr, width: frame.width, height: frame.height, index: index
            ).forEach(each)
        }
        try renderer.finish().forEach(each)
    }

    private static func filter(_ clip: URL, remaster: Bool) throws {
        let frames = try held(clip)
        let renderer = try makeRenderer(remaster: remaster)
        let result = try measure {
            var rendered = 0
            try render(renderer, frames, count: filteredFrames) { _ in rendered += 1 }
            return rendered
        }
        report(.filter, frames: result.frames, seconds: result.seconds)
    }

    private static func encode(_ clip: URL, into folder: URL) async throws {
        var pictures: [CVPixelBuffer] = []
        try render(makeRenderer(remaster: false), held(clip), count: 30) { pictures.append($0) }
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
        let result = try await ConversionJob().run(
            ConversionRequest(sources: [clip], outputDirectory: folder, clip: settings, analysis: analysis))
        report(.job, frames: result.frames, seconds: Date.now.timeIntervalSince(start))
        try FileManager.default.removeItem(at: result.output)
    }
}
