// SPDX-License-Identifier: AGPL-3.0-only

import AVFoundation
import Foundation
import TemperlineEngine
import TemperlineMPEG
import Testing

@testable import TemperlineMedia

let ffmpegPath = ["/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg"]
    .first { FileManager.default.isExecutableFile(atPath: $0) }

func ffmpeg(_ arguments: [String]) throws {
    let process = Process()
    process.executableURL = URL(filePath: ffmpegPath ?? "")
    process.arguments = ["-v", "error", "-y", "-nostdin"] + arguments
    try process.run()
    process.waitUntilExit()
    try #require(process.terminationStatus == 0)
}

func clip(in directory: URL, name: String, seconds: Int = 3) throws -> URL {
    let url = directory.appending(path: "\(name).mpg")
    try ffmpeg([
        "-f", "lavfi", "-i", "testsrc2=size=720x576:rate=50:duration=\(seconds)",
        "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000:duration=\(seconds)", "-ac", "2",
        "-vf", "tinterlace=interleave_top,fieldorder=tff", "-pix_fmt", "yuv420p",
        "-target", "pal-dvd", "-aspect", "16:9", "-flags", "+ilme+ildct", url.path,
    ])
    return url
}

private func packets(_ url: URL, in directory: URL) throws -> Data {
    let target = directory.appending(path: "\(UUID().uuidString).ac3")
    try ffmpeg(["-i", url.path, "-map", "0:a", "-c", "copy", "-f", "ac3", target.path])
    return try Data(contentsOf: target)
}

func scratch() throws -> URL {
    let url = FileManager.default.temporaryDirectory.appending(path: "temperline-media-\(UUID().uuidString)")
    try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
    return url
}

@Suite(.enabled(if: ffmpegPath != nil), .serialized)
struct ConversionTests {
    @Test(arguments: [VideoFormat.hevc, .h264])
    func convertsWithIdenticalAudioAndDoubleFrameRate(format: VideoFormat) async throws {
        let directory = try scratch()
        defer { try? FileManager.default.removeItem(at: directory) }
        let source = try clip(in: directory, name: "tape")
        let recorded = Date(timeIntervalSince1970: 1_344_000_000)
        try FileManager.default.setAttributes([.modificationDate: recorded], ofItemAtPath: source.path)
        let original = try Data(contentsOf: source)
        let job = ConversionJob(context: try MetalContext())
        let request = ConversionRequest(
            sources: [source], outputDirectory: directory.appending(path: "out"),
            settings: OutputSettings(format: format))
        let result = try await job.run(request)
        #expect(result.output.lastPathComponent == "tape.mp4")
        #expect(result.frames == 150)
        #expect(try packets(result.output, in: directory) == packets(source, in: directory))
        #expect(try Data(contentsOf: source) == original)
        let attributes = try FileManager.default.attributesOfItem(atPath: result.output.path)
        #expect(attributes[.modificationDate] as? Date == recorded)
        let track = try #require(try await AVURLAsset(url: result.output).loadTracks(withMediaType: .video).first)
        #expect(try await track.load(.naturalSize) == CGSize(width: 1280, height: 720))
        #expect(try await track.load(.nominalFrameRate) == 50)
        let second = try await job.run(request)
        #expect(second.output.lastPathComponent == "tape 2.mp4")
    }

    @Test func splitPartsBecomeOneContinuousFile() async throws {
        let directory = try scratch()
        defer { try? FileManager.default.removeItem(at: directory) }
        let parts = [try clip(in: directory, name: "M2U00001", seconds: 2), try clip(in: directory, name: "M2U00002", seconds: 1)]
        let result = try await ConversionJob(context: try MetalContext()).run(
            ConversionRequest(sources: parts, outputDirectory: directory.appending(path: "out")))
        #expect(result.frames == 150)
    }

    @Test func trimmedClipKeepsOnlyTheMarkedRangeWithMatchingAudio() async throws {
        let directory = try scratch()
        defer { try? FileManager.default.removeItem(at: directory) }
        let source = try clip(in: directory, name: "trim")
        var settings = ClipSettings.default
        settings.trim = TrimRange(start: 1, end: 2)
        let result = try await ConversionJob(context: try MetalContext()).run(
            ConversionRequest(sources: [source], outputDirectory: directory.appending(path: "out"), clip: settings))
        #expect(result.frames == 50)
        let asset = AVURLAsset(url: result.output)
        #expect(abs(try await asset.load(.duration).seconds - 1) < 0.05)
        let audio = try #require(try await asset.loadTracks(withMediaType: .audio).first)
        let heard = try await audio.load(.timeRange)
        #expect(heard.start == .zero)
        #expect(abs(heard.duration.seconds - 1) < 0.001)
        let kept = try packets(result.output, in: directory)
        #expect(try packets(source, in: directory).range(of: kept) != nil)
    }

    @Test func stabilisedClipKeepsEveryFrameAndTheAudio() async throws {
        let directory = try scratch()
        defer { try? FileManager.default.removeItem(at: directory) }
        let source = try clip(in: directory, name: "steady")
        var settings = ClipSettings.default
        settings.stabilisation = 60
        let result = try await ConversionJob(context: try MetalContext()).run(
            ConversionRequest(sources: [source], outputDirectory: directory.appending(path: "out"), clip: settings))
        #expect(result.frames == 150)
        #expect(try packets(result.output, in: directory) == packets(source, in: directory))
    }

    @Test func cancellationLeavesNoFileBehind() async throws {
        let directory = try scratch()
        defer { try? FileManager.default.removeItem(at: directory) }
        let source = try clip(in: directory, name: "long", seconds: 8)
        let output = directory.appending(path: "out")
        let job = ConversionJob(context: try MetalContext())
        let task = Task { try await job.run(ConversionRequest(sources: [source], outputDirectory: output)) }
        while (try? FileManager.default.contentsOfDirectory(atPath: output.path))?.isEmpty ?? true {
            try await Task.sleep(for: .milliseconds(5))
        }
        task.cancel()
        await #expect(throws: CancellationError.self) { try await task.value }
        #expect(try FileManager.default.contentsOfDirectory(atPath: output.path).isEmpty)
    }

    @Test func batchConvertsEveryClipAndReportsDrained() async throws {
        let directory = try scratch()
        defer { try? FileManager.default.removeItem(at: directory) }
        let sources = [try clip(in: directory, name: "one", seconds: 20), try clip(in: directory, name: "two", seconds: 1)]
        let output = directory.appending(path: "out")
        let (events, continuation) = AsyncStream.makeStream(of: BatchEvent.self)
        let batch = BatchConverter(context: try MetalContext()) { continuation.yield($0) }
        await batch.enqueue(sources.map {
            BatchItem(id: UUID(), request: ConversionRequest(sources: [$0], outputDirectory: output))
        })
        var finished: [String] = []
        for await event in events {
            if case .finished(_, let result) = event { finished.append(result.output.lastPathComponent) }
            if case .failed(_, let error) = event { Issue.record(error) }
            if case .drained = event { break }
        }
        #expect(finished.sorted() == ["one.mp4", "two.mp4"])
    }

    @Test func truncatedOutputFailsTheCheck() async throws {
        let directory = try scratch()
        defer { try? FileManager.default.removeItem(at: directory) }
        let source = try clip(in: directory, name: "check", seconds: 1)
        let result = try await ConversionJob(context: try MetalContext()).run(
            ConversionRequest(sources: [source], outputDirectory: directory.appending(path: "out")))
        let expectation = OutputExpectation(
            frames: result.frames + 1, duration: Rational(1), size: Raster(width: 1280, height: 720),
            format: .hevc, isPAL: true, audioChannels: 2)
        await #expect(throws: ConversionError.self) {
            try await OutputVerifier.verify(result.output, expecting: expectation)
        }
    }
}
