// SPDX-License-Identifier: AGPL-3.0-only

import AVFoundation
import TemperlineMPEG

struct OutputExpectation: Sendable {
    var frames: Int
    var duration: Rational
    var size: Raster
    var format: VideoFormat
    var isPAL: Bool
    var audioChannels: Int?
}

enum OutputVerifier {
    static func verify(_ url: URL, expecting expected: OutputExpectation) async throws {
        let asset = AVURLAsset(
            url: url,
            options: [AVURLAssetPreferPreciseDurationAndTimingKey: true, AVURLAssetOverrideMIMETypeKey: "video/mp4"])
        guard let video = try await asset.loadTracks(withMediaType: .video).first else {
            throw ConversionError.verificationFailed("video track")
        }
        let (size, range, formats) = try await video.load(.naturalSize, .timeRange, .formatDescriptions)
        try check(Int(size.width) == expected.size.width && Int(size.height) == expected.size.height, "size")
        try check(abs(range.duration.seconds - expected.duration.seconds) < 0.1, "duration")
        guard let format = formats.first else { throw ConversionError.verificationFailed("format") }
        try checkTags(format, expected: expected)
        try check(try countSamples(asset, track: video) == expected.frames, "frame count")
        let audio = try await asset.loadTracks(withMediaType: .audio).first
        guard let channels = expected.audioChannels else { return }
        let descriptions = try await audio?.load(.formatDescriptions)
        let found = descriptions?.first.flatMap { CMAudioFormatDescriptionGetStreamBasicDescription($0) }
        try check(found.map { Int($0.pointee.mChannelsPerFrame) } == channels, "audio channels")
    }

    private static func check(_ condition: Bool, _ name: String) throws {
        if !condition { throw ConversionError.verificationFailed(name) }
    }

    private static func checkTags(_ format: CMFormatDescription, expected: OutputExpectation) throws {
        let primaries = expected.isPAL
            ? kCMFormatDescriptionColorPrimaries_EBU_3213 : kCMFormatDescriptionColorPrimaries_SMPTE_C
        let wanted: [(CFString, CFString)] = [
            (kCMFormatDescriptionExtension_ColorPrimaries, primaries),
            (kCMFormatDescriptionExtension_TransferFunction, kCMFormatDescriptionTransferFunction_ITU_R_709_2),
            (kCMFormatDescriptionExtension_YCbCrMatrix, kCMFormatDescriptionYCbCrMatrix_ITU_R_601_4),
        ]
        for (key, value) in wanted {
            let found = CMFormatDescriptionGetExtension(format, extensionKey: key) as? String
            try check(found == value as String, "colour tag \(key)")
        }
    }

    private static func countSamples(_ asset: AVURLAsset, track: AVAssetTrack) throws -> Int {
        let reader = try AVAssetReader(asset: asset)
        let output = AVAssetReaderTrackOutput(track: track, outputSettings: nil)
        output.alwaysCopiesSampleData = false
        reader.add(output)
        guard reader.startReading() else { throw ConversionError.verificationFailed("read") }
        var count = 0
        while let sample = output.copyNextSampleBuffer() {
            count += CMSampleBufferGetNumSamples(sample)
        }
        try check(reader.status == .completed, "read")
        return count
    }
}
