// SPDX-License-Identifier: AGPL-3.0-only

import AVFoundation
import Foundation
import TemperlineAnalysis
import TemperlineEngine
import TemperlineMPEG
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

private func shownFrames(_ source: URL, configuration: EngineConfiguration) throws -> [RenderedFrame] {
    let file = try MediaFile(url: source)
    let engine = try VideoEngine(context: MetalContext(), configuration: configuration)
    var reader = file.video(from: .zero)
    var frames: [RenderedFrame] = []
    let period = Rational(file.info.frameRate.denominator, file.info.frameRate.numerator)
    while let frame = try reader.next() { frames += try engine.process(frame, framePeriod: period) }
    return frames + (try engine.finish())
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
        let result = try await ConversionJob(context: try MetalContext()).run(ConversionRequest(
            sources: [source], outputDirectory: directory.appending(path: "out"), clip: clip))
        let info = try MediaFile(url: source).info
        let shown = try shownFrames(
            source,
            configuration: EngineConfiguration(
                source: info.raster, output: OutputSizing.size(raster: info.raster, shape: info.shape, setting: .hd720),
                scan: info.scan, tenBit: true, detail: .natural, remaster: clip.remaster))
        let written = try await writtenFrames(result.output)
        try #require(shown.count == written.count)
        var error = 0.0
        var samples = 0
        for (preview, file) in zip(shown, written) {
            try preview.wait()
            let expected = luma(preview.pixelBuffer)
            let actual = luma(file)
            try #require(expected.count == actual.count)
            for (a, b) in zip(expected, actual) { error += Double((a - b) * (a - b)); samples += 1 }
        }
        let psnr = 10 * log10(1023 * 1023 * Double(samples) / max(error, 1))
        #expect(psnr >= 41)
    }
}
