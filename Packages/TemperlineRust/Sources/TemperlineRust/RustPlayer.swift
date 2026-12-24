// SPDX-License-Identifier: AGPL-3.0-only

import CTemperline
import CoreVideo
import Foundation

public struct RustAudioPacket: Sendable {
    public var data: [UInt8]
    public var time: RustTime
    public var duration: RustTime
    public var samples: Int
    public var format: RustClipInfo.Audio
}

public struct RustPlayerChange: Sendable, Equatable {
    public var rebuilt: Bool
    public var needsMotion: Bool
}

public struct RustPlayerFrame: Sendable, Equatable {
    public var width: Int
    public var height: Int
    public var time: RustTime
}

public final class RustPlayer {
    public enum Side: Sendable {
        case before, after

        var code: UInt32 { UInt32(self == .before ? TL_SIDE_BEFORE : TL_SIDE_AFTER) }
    }

    private let handle: OpaquePointer

    public init(_ recording: RustRecording) throws {
        var created: OpaquePointer?
        try RustFailure.check(tl_player_create(recording.handle, &created))
        guard let created else { throw RustFailure(kind: .renderFailed, message: "no player") }
        handle = created
    }

    deinit {
        tl_player_destroy(handle)
    }

    public func configure(
        analysis: RustAnalysis, clip: RustClipSettings, output: RustOutputSettings, fullQuality: Bool
    ) throws -> RustPlayerChange {
        var (clip, output) = (clip.raw, output.raw)
        var change = TlPlayerChange()
        try RustFailure.check(
            tl_player_configure(handle, analysis.handle, &clip, &output, fullQuality, &change))
        return RustPlayerChange(rebuilt: change.rebuilt, needsMotion: change.needs_motion)
    }

    public func setMotion(_ motion: RustMotion) throws {
        try RustFailure.check(tl_player_set_motion(handle, motion.handle))
    }

    public func still(at time: RustTime) throws {
        try RustFailure.check(tl_player_still(handle, time.raw))
    }

    public func refresh(at time: RustTime) throws {
        try RustFailure.check(tl_player_refresh(handle, time.raw))
    }

    public func start(at time: RustTime) throws {
        try RustFailure.check(tl_player_start(handle, time.raw))
    }

    public func step() throws -> Bool {
        let status = tl_player_step(handle)
        if status == TL_END { return false }
        try RustFailure.check(status)
        return true
    }

    public func stop() throws {
        try RustFailure.check(tl_player_stop(handle))
    }

    public func frames(_ side: Side) throws -> [RustPlayerFrame] {
        try (0..<tl_player_frame_count(handle, side.code)).map { index in
            var frame = TlPlayerFrame()
            try RustFailure.check(tl_player_frame(handle, side.code, index, &frame))
            return RustPlayerFrame(width: frame.width, height: frame.height, time: RustTime(frame.time))
        }
    }

    public func copyFrame(_ side: Side, _ index: Int, into buffer: CVPixelBuffer) throws {
        _ = try copyPlanes(into: buffer) { time, luma, lumaStride, chroma, chromaStride in
            tl_player_copy_frame(handle, side.code, index, time, luma, lumaStride, chroma, chromaStride)
        }
    }

    public func nextAudio(until: RustTime) throws -> RustAudioPacket? {
        var packet = TlAudioPacket()
        let status = tl_player_next_audio(handle, until.raw, &packet)
        if status == TL_END { return nil }
        try RustFailure.check(status)
        let codec: RustClipInfo.AudioCodec = switch Int32(packet.codec) {
        case TL_AUDIO_AC3: .ac3
        case TL_AUDIO_MPEG_LAYER2: .mpegLayer2
        default: .lpcm
        }
        return RustAudioPacket(
            data: Array(UnsafeBufferPointer(start: packet.data, count: packet.length)),
            time: RustTime(packet.time), duration: RustTime(packet.duration), samples: packet.samples,
            format: RustClipInfo.Audio(
                codec: codec, sampleRate: Int(packet.sample_rate), channels: Int(packet.channels),
                bitsPerSample: Int(packet.bits_per_sample)))
    }
}

public struct RustThumbnail: Sendable {
    public var width: Int
    public var height: Int
    public var rgba: Data
}

extension RustRecording {
    public func thumbnail(maximumWidth: Int) throws -> RustThumbnail {
        let widest = 720
        let tallest = 576
        var rgba = Data(count: min(max(maximumWidth, 0), widest) * tallest * 4)
        var (width, height) = (0, 0)
        let status = rgba.withUnsafeMutableBytes { bytes in
            tl_thumbnail(
                handle, maximumWidth, bytes.bindMemory(to: UInt8.self).baseAddress, bytes.count, &width, &height)
        }
        try RustFailure.check(status)
        return RustThumbnail(width: width, height: height, rgba: rgba.prefix(width * height * 4))
    }
}
