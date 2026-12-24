// SPDX-License-Identifier: AGPL-3.0-only

import AVFoundation
import Foundation
import Testing

import TemperlineRust

private struct Scratch {
    let folder: URL

    init() throws {
        folder = FileManager.default.temporaryDirectory.appendingPathComponent("temperline-rust-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    }

    func clip() throws -> URL {
        let url = folder.appendingPathComponent("tape.mpg")
        let ffmpeg = Process()
        ffmpeg.executableURL = URL(fileURLWithPath: "/usr/bin/env")
        ffmpeg.arguments = [
            "ffmpeg", "-v", "error", "-nostdin", "-f", "lavfi", "-i", "testsrc2=size=720x576:rate=50:duration=1",
            "-f", "lavfi", "-i", "sine=sample_rate=48000:duration=1", "-ac", "2",
            "-vf", "tinterlace=interleave_top,fieldorder=tff", "-pix_fmt", "yuv420p", "-target", "pal-dvd",
            "-aspect", "16:9", "-flags", "+ilme+ildct", url.path,
        ]
        ffmpeg.environment = ["PATH": "/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin"]
        try ffmpeg.run()
        ffmpeg.waitUntilExit()
        try #require(ffmpeg.terminationStatus == 0)
        return url
    }
}

@Test func aClipIsAnalysedAndConverted() async throws {
    let scratch = try Scratch()
    defer { try? FileManager.default.removeItem(at: scratch.folder) }
    let source = try scratch.clip()
    let recording = try RustRecording(urls: [source])
    #expect(try recording.info() == RustRecording.probe(source))
    var probed = 0
    let analysis = try RustAnalysis.analyse(recording) { frames in
        probed += frames.count
        return RustSceneHints(labels: ["snow"], faceCount: 1, skinTint: SIMD2(-0.1, 0.1))
    }
    #expect(probed > 0)
    #expect(try analysis.info().clip.scan == .topFirst)
    let restored = try RustAnalysis(encoded: analysis.encoded())
    #expect(restored.encoded() == analysis.encoded())
    #expect(restored.reason == analysis.reason)
    let settings = RustOutputSettings()
    let size = try restored.outputSize(clip: RustClipSettings(), output: settings)
    #expect(size == (1280, 720))
    let output = scratch.folder.appendingPathComponent("tape.mp4")
    let recordedAt = Date(timeIntervalSince1970: 1_344_000_000)
    var previewed = 0
    let result = try RustConverter.convert(
        recording, analysis: restored, output: settings, to: output, recordedAt: recordedAt
    ) { progress in
        previewed = progress.luma.count
    }
    #expect(result.frames == 50)
    #expect(result.audioChannels == 2)
    #expect(previewed == 1280 * 720 * 2)
    let asset = AVURLAsset(url: output)
    let video = try #require(try await asset.loadTracks(withMediaType: .video).first)
    let (natural, rate) = try await video.load(.naturalSize, .nominalFrameRate)
    #expect(natural == CGSize(width: 1280, height: 720))
    #expect(rate == 50)
    let written = try await asset.load(.creationDate)?.load(.dateValue)
    #expect(written == recordedAt)
}

@Test func failuresAreTypedAndLeaveNoOutput() throws {
    let scratch = try Scratch()
    defer { try? FileManager.default.removeItem(at: scratch.folder) }
    let source = try scratch.clip()
    let recording = try RustRecording(urls: [source])
    let analysis = try RustAnalysis.analyse(recording)
    let output = scratch.folder.appendingPathComponent("tape.mp4")
    let control = try RustControl()
    control.cancel()
    #expect(failure { _ = try RustConverter.convert(recording, analysis: analysis, to: output, control: control) }
        == .cancelled)
    #expect(!FileManager.default.fileExists(atPath: output.path))
    #expect(failure { _ = try RustConverter.convert(recording, analysis: analysis, to: source) } == .outputExists)
    #expect(failure { _ = try RustAnalysis(encoded: Data([1, 2, 3])) } == .invalidArgument)
    try Data(repeating: 0x5A, count: 4096).write(to: output)
    #expect(failure { _ = try RustRecording(urls: [output]) } == .unreadable)
}

@Test func aPlayerShowsStillsAndPlaysWithSound() throws {
    let scratch = try Scratch()
    defer { try? FileManager.default.removeItem(at: scratch.folder) }
    let recording = try RustRecording(urls: [try scratch.clip()])
    let analysis = try RustAnalysis.analyse(recording)
    let player = try RustPlayer(recording)
    var clip = RustClipSettings()
    clip.stabilisation = 50
    let change = try player.configure(analysis: analysis, clip: clip, output: RustOutputSettings(), fullQuality: false)
    #expect(change.rebuilt && change.needsMotion)
    let motion = try RustMotion.analyse(recording, analysis: analysis, clip: clip)
    try player.setMotion(RustMotion(encoded: motion.encoded()))
    let half = RustTime(numerator: 1, denominator: 2)
    try player.still(at: half)
    #expect(try player.frames(.before).map(\.width) == [1024])
    let after = try #require(try player.frames(.after).first)
    #expect((after.width, after.height, after.time) == (1280, 720, half))
    var buffer: CVPixelBuffer?
    CVPixelBufferCreate(
        nil, after.width, after.height, kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange, nil, &buffer)
    try player.copyFrame(.after, 0, into: try #require(buffer))
    try player.start(at: half)
    var shown = 0
    var packets = 0
    while try player.step() {
        shown += try player.frames(.after).count
        while try player.nextAudio(until: RustTime(numerator: 2, denominator: 1)) != nil { packets += 1 }
    }
    shown += try player.frames(.after).count
    #expect(shown == 24)
    #expect(packets > 0)
    let thumbnail = try recording.thumbnail(maximumWidth: 192)
    #expect(thumbnail.rgba.count == thumbnail.width * thumbnail.height * 4)
}

private func failure(_ work: () throws -> Void) -> RustFailure.Kind? {
    do {
        try work()
        return nil
    } catch {
        return (error as? RustFailure)?.kind
    }
}
