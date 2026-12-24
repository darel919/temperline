// SPDX-License-Identifier: AGPL-3.0-only

import CTemperline
import Foundation

public struct RustClipSettings: Sendable, Equatable {
    public enum FieldOrder: Sendable { case automatic, topFirst, bottomFirst }
    public enum Shape: Sendable { case automatic, fourByThree, sixteenByNine }

    public var fieldOrder: FieldOrder = .automatic
    public var shape: Shape = .automatic
    public var autoColour = true
    public var amount = 100.0
    public var brightness = 0.0
    public var contrast = 0.0
    public var warmth = 0.0
    public var colour = 0.0
    public var trimStart: Double?
    public var trimEnd: Double?
    public var stabilisation: Double?
    public var remaster = true

    public init() {}

    var raw: TlClipSettings {
        let order = switch fieldOrder {
        case .automatic: TL_FIELD_ORDER_AUTOMATIC
        case .topFirst: TL_FIELD_ORDER_TOP_FIRST
        case .bottomFirst: TL_FIELD_ORDER_BOTTOM_FIRST
        }
        let shown = switch shape {
        case .automatic: TL_SHAPE_AUTOMATIC
        case .fourByThree: TL_SHAPE_FOUR_BY_THREE
        case .sixteenByNine: TL_SHAPE_SIXTEEN_BY_NINE
        }
        return TlClipSettings(
            field_order: UInt32(order), shape: UInt32(shown), amount: amount, brightness: brightness,
            contrast: contrast, warmth: warmth, colour: colour, trim_start: trimStart ?? 0,
            trim_end: trimEnd ?? 0, stabilisation: stabilisation ?? 0, has_trim_start: trimStart != nil,
            has_trim_end: trimEnd != nil, has_stabilisation: stabilisation != nil, auto_colour: autoColour,
            remaster: remaster)
    }
}

public struct RustOutputSettings: Sendable, Equatable {
    public enum Codec: Sendable { case hevc, h264 }
    public enum Size: Sendable { case original, hd720, hd1080 }

    public var codec: Codec
    public var size: Size
    public var detail: RustConfiguration.Detail

    public init(codec: Codec = .hevc, size: Size = .hd720, detail: RustConfiguration.Detail = .natural) {
        self.codec = codec
        self.size = size
        self.detail = detail
    }

    var raw: TlOutputSettings {
        let format = switch codec {
        case .hevc: TL_CODEC_HEVC
        case .h264: TL_CODEC_H264
        }
        let dimensions = switch size {
        case .original: TL_SIZE_ORIGINAL
        case .hd720: TL_SIZE_HD720
        case .hd1080: TL_SIZE_HD1080
        }
        let sharpening = switch detail {
        case .off: TL_DETAIL_OFF
        case .natural: TL_DETAIL_NATURAL
        case .crisp: TL_DETAIL_CRISP
        }
        return TlOutputSettings(codec: UInt32(format), size: UInt32(dimensions), detail: UInt32(sharpening))
    }
}

public struct RustProgress {
    public let framesDone: Int
    public let framesTotal: Int
    public let width: Int
    public let height: Int
    public let tenBit: Bool
    public let time: RustTime
    public let luma: UnsafeBufferPointer<UInt8>
    public let chroma: UnsafeBufferPointer<UInt8>
}

public struct RustConversionResult: Sendable, Equatable {
    public var frames: Int
    public var expectedFrames: Int
    public var duration: RustTime
    public var codec: RustOutputSettings.Codec
    public var tenBit: Bool
    public var hardware: Bool
    public var audioChannels: Int?
    public var repairedDamage: Bool
}

private final class ProgressBox {
    let report: (RustProgress) -> Void

    init(_ report: @escaping (RustProgress) -> Void) {
        self.report = report
    }
}

public enum RustConverter {
    public static func convert(
        _ recording: RustRecording, analysis: RustAnalysis, clip: RustClipSettings = RustClipSettings(),
        output: RustOutputSettings = RustOutputSettings(), to url: URL, recordedAt: Date? = nil,
        sampleSeconds: Int? = nil, control: RustControl? = nil, progress: (RustProgress) -> Void = { _ in }
    ) throws -> RustConversionResult {
        try withoutActuallyEscaping(progress) { progress in
            let box = ProgressBox(progress)
            var result = TlConversionResult()
            let status = url.withUnsafeFileSystemRepresentation { path in
                var request = TlConversionRequest(
                    clip: clip.raw, output: output.raw, path: path,
                    recorded_at_unix_seconds: recordedAt.flatMap {
                        Int64(exactly: $0.timeIntervalSince1970.rounded(.down))
                    } ?? 0,
                    sample_seconds: sampleSeconds.flatMap(UInt32.init(exactly:)) ?? 0,
                    has_recorded_at: recordedAt != nil, has_sample_seconds: sampleSeconds != nil)
                return withExtendedLifetime(box) {
                    tl_convert(
                        recording.handle, analysis.handle, &request, control?.handle,
                        Unmanaged.passUnretained(box).toOpaque(),
                        { context, found in
                            guard let context, let found = found?.pointee else { return }
                            let box = Unmanaged<ProgressBox>.fromOpaque(context).takeUnretainedValue()
                            box.report(RustProgress(found))
                        }, &result)
                }
            }
            try RustFailure.check(status)
            return RustConversionResult(result)
        }
    }
}

extension RustProgress {
    init(_ raw: TlProgress) {
        self.init(
            framesDone: Int(clamping: raw.frames_done), framesTotal: Int(clamping: raw.frames_total),
            width: raw.width, height: raw.height, tenBit: raw.ten_bit, time: RustTime(raw.time),
            luma: UnsafeBufferPointer(start: raw.luma, count: raw.luma_length),
            chroma: UnsafeBufferPointer(start: raw.chroma, count: raw.chroma_length))
    }
}

extension RustConversionResult {
    init(_ raw: TlConversionResult) {
        self.init(
            frames: Int(clamping: raw.frames), expectedFrames: Int(clamping: raw.expected_frames),
            duration: RustTime(raw.duration), codec: raw.codec == UInt32(TL_CODEC_HEVC) ? .hevc : .h264,
            tenBit: raw.ten_bit, hardware: raw.hardware,
            audioChannels: raw.audio_channels > 0 ? Int(raw.audio_channels) : nil,
            repairedDamage: raw.repaired_damage)
    }
}
