// SPDX-License-Identifier: AGPL-3.0-only

import AVFoundation
import Foundation
import TemperlineRust
import Testing

@testable import TemperlineMedia

private func grainyClip(in directory: URL) throws -> URL {
    let url = directory.appending(path: "grain.mpg")
    try ffmpeg([
        "-f", "lavfi", "-i", "testsrc2=size=720x576:rate=50:duration=1",
        "-vf", "noise=alls=10:allf=t,tinterlace=interleave_top,fieldorder=tff", "-pix_fmt", "yuv420p",
        "-target", "pal-dvd", "-aspect", "16:9", "-flags", "+ilme+ildct", url.path,
    ])
    return url
}

private func luma(_ buffer: CVPixelBuffer) -> [Int] {
    CVPixelBufferLockBaseAddress(buffer, .readOnly)
    defer { CVPixelBufferUnlockBaseAddress(buffer, .readOnly) }
    guard let base = CVPixelBufferGetBaseAddressOfPlane(buffer, 0) else { return [] }
    let width = CVPixelBufferGetWidthOfPlane(buffer, 0)
    let stride = CVPixelBufferGetBytesPerRowOfPlane(buffer, 0)
    return (0..<CVPixelBufferGetHeightOfPlane(buffer, 0)).flatMap { row in
        let line = (base + row * stride).assumingMemoryBound(to: UInt16.self)
        return (0..<width).map { Int(line[$0] >> 6) }
    }
}

private func shownFrames(_ source: URL, remaster: Bool) throws -> [CVPixelBuffer] {
    let engine = try RustEngine(
        RustConfiguration(
            sourceWidth: 720, sourceHeight: 576, outputWidth: 1280, outputHeight: 720, scan: .topFirst,
            detail: .natural, tenBit: true, draft: false, remaster: remaster))
    try engine.setNoise(0.008)
    let reader = try RustVideoReader(data: Data(contentsOf: source), position: 0, origin: nil)
    var frames: [CVPixelBuffer] = []
    func collect() throws {
        for index in 0..<engine.frameCount {
            var buffer: CVPixelBuffer?
            CVPixelBufferCreate(
                nil, 1280, 720, kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange, nil, &buffer)
            let target = try #require(buffer)
            _ = try engine.copyFrame(index, into: target)
            frames.append(target)
        }
    }
    while let picture = try reader.next() {
        try engine.process(
            luma: picture.luma, cb: picture.cb, cr: picture.cr, width: picture.width, height: picture.height,
            time: RustTime(numerator: picture.timeNumerator, denominator: picture.timeDenominator),
            framePeriod: RustTime(numerator: 1, denominator: 25), limit: nil)
        try collect()
    }
    try engine.finish(limit: nil)
    try collect()
    return frames
}

private func writtenFrames(_ url: URL) async throws -> [CVPixelBuffer] {
    let asset = AVURLAsset(url: url)
    let track = try #require(try await asset.loadTracks(withMediaType: .video).first)
    let reader = try AVAssetReader(asset: asset)
    let output = AVAssetReaderTrackOutput(
        track: track,
        outputSettings: [kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange])
    reader.add(output)
    #expect(reader.startReading())
    var frames: [CVPixelBuffer] = []
    while let sample = output.copyNextSampleBuffer() {
        if let buffer = CMSampleBufferGetImageBuffer(sample) { frames.append(buffer) }
    }
    return frames
}

@Suite(.enabled(if: ffmpegPath != nil), .serialized)
struct ExportFidelityTests {
    @Test func theWrittenFileKeepsTheGrainThePreviewShows() async throws {
        let directory = try scratch()
        defer { try? FileManager.default.removeItem(at: directory) }
        let source = try grainyClip(in: directory)
        var clip = ClipSettings.default
        clip.autoColour = false
        let result = try await ConversionJob().run(ConversionRequest(
            sources: [source], outputDirectory: directory.appending(path: "out"), clip: clip))
        let shown = try shownFrames(source, remaster: clip.remaster)
        let written = try await writtenFrames(result.output)
        try #require(shown.count == written.count)
        var error = 0.0
        var samples = 0
        for (preview, file) in zip(shown, written) {
            let expected = luma(preview)
            let actual = luma(file)
            try #require(expected.count == actual.count)
            for (a, b) in zip(expected, actual) { error += Double((a - b) * (a - b)); samples += 1 }
        }
        let psnr = 10 * log10(1023 * 1023 * Double(samples) / max(error, 1))
        #expect(psnr >= 41)
    }
}
