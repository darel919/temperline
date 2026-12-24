// SPDX-License-Identifier: AGPL-3.0-only

import AVFoundation
import TemperlineEngine
import TemperlineMPEG
import VideoToolbox

struct MovieWriter {
    private let writer: AVAssetWriter
    private let video: AVAssetWriterInput
    private let adaptor: AVAssetWriterInputPixelBufferAdaptor
    private let audio: AVAssetWriterInput?
    private let audioFormat: CMAudioFormatDescription?

    static let hevcQuality = 0.6
    static let h264Quality = 0.7

    init(
        url: URL, fileType: AVFileType, configuration: EngineConfiguration, format: VideoFormat,
        audio info: AudioInfo?, recordedAt: Date?
    ) throws {
        writer = try AVAssetWriter(outputURL: url, fileType: fileType)
        video = AVAssetWriterInput(
            mediaType: .video, outputSettings: Self.videoSettings(configuration, format: format))
        video.expectsMediaDataInRealTime = false
        adaptor = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: video, sourcePixelBufferAttributes: nil)
        writer.add(video)
        if let info {
            audioFormat = try AudioSamples.format(for: info)
            let input = AVAssetWriterInput(mediaType: .audio, outputSettings: nil, sourceFormatHint: audioFormat)
            input.expectsMediaDataInRealTime = false
            guard writer.canAdd(input) else { throw ConversionError.writerFailed("audio") }
            writer.add(input)
            audio = input
        } else {
            (audio, audioFormat) = (nil, nil)
        }
        if let recordedAt { writer.metadata = [Self.creationDate(recordedAt)] }
        guard writer.startWriting() else { throw Self.failure(writer) }
        writer.startSession(atSourceTime: .zero)
    }

#if TEMPERLINE_RUST_ENGINE
    private static let prioritisesEncodingSpeed = true
#else
    private static let prioritisesEncodingSpeed = false
#endif

    private static func videoSettings(_ configuration: EngineConfiguration, format: VideoFormat) -> [String: Any] {
        let isHEVC = format == .hevc
        let compression: [String: Any] = [
            AVVideoQualityKey: isHEVC ? hevcQuality : h264Quality,
            kVTCompressionPropertyKey_PrioritizeEncodingSpeedOverQuality as String: prioritisesEncodingSpeed,
            AVVideoMaxKeyFrameIntervalDurationKey: 0.5,
            AVVideoProfileLevelKey: isHEVC
                ? kVTProfileLevel_HEVC_Main10_AutoLevel as String : AVVideoProfileLevelH264HighAutoLevel,
        ]
        return [
            AVVideoCodecKey: isHEVC ? AVVideoCodecType.hevc : AVVideoCodecType.h264,
            AVVideoWidthKey: configuration.output.width,
            AVVideoHeightKey: configuration.output.height,
            AVVideoColorPropertiesKey: [
                AVVideoColorPrimariesKey: configuration.source.isPAL
                    ? AVVideoColorPrimaries_EBU_3213 : AVVideoColorPrimaries_SMPTE_C,
                AVVideoTransferFunctionKey: AVVideoTransferFunction_ITU_R_709_2,
                AVVideoYCbCrMatrixKey: AVVideoYCbCrMatrix_ITU_R_601_4,
            ],
            AVVideoCompressionPropertiesKey: compression,
        ]
    }

    private static func creationDate(_ date: Date) -> AVMetadataItem {
        let item = AVMutableMetadataItem()
        item.identifier = .commonIdentifierCreationDate
        item.value = ISO8601DateFormatter().string(from: date) as NSString
        return item
    }

    private static func failure(_ writer: AVAssetWriter) -> ConversionError {
        .writerFailed(writer.error?.localizedDescription ?? "unknown")
    }

    var wantsVideo: Bool { video.isReadyForMoreMediaData }

    var wantsAudio: Bool { audio?.isReadyForMoreMediaData ?? false }

    func append(_ frame: RenderedFrame, at presentation: Rational) throws {
        let time = CMTime(value: presentation.numerator, timescale: CMTimeScale(presentation.denominator))
        guard adaptor.append(frame.pixelBuffer, withPresentationTime: time) else { throw Self.failure(writer) }
    }

    func append(_ packet: AudioPacket) throws {
        guard let audio, let audioFormat else { return }
        guard audio.append(try AudioSamples.buffer(packet, format: audioFormat)) else { throw Self.failure(writer) }
    }

    func finishAudio() {
        audio?.markAsFinished()
    }

    func finishVideo() {
        video.markAsFinished()
    }

    func finish(at end: Rational) async throws {
        writer.endSession(atSourceTime: CMTime(value: end.numerator, timescale: CMTimeScale(end.denominator)))
        await writer.finishWriting()
        guard writer.status == .completed else { throw Self.failure(writer) }
    }

    func cancel() {
        writer.cancelWriting()
    }
}
