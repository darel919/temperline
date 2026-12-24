// SPDX-License-Identifier: AGPL-3.0-only

import CTemperline
import Foundation

public final class RustControl: Sendable {
    nonisolated(unsafe) let handle: OpaquePointer

    public init() throws {
        guard let handle = tl_control_create() else {
            throw RustFailure(kind: .allocationFailed, message: "no control")
        }
        self.handle = handle
    }

    deinit {
        tl_control_destroy(handle)
    }

    public func pause() {
        _ = tl_control_pause(handle)
    }

    public func resume() {
        _ = tl_control_resume(handle)
    }

    public func cancel() {
        _ = tl_control_cancel(handle)
    }
}

public struct RustClipInfo: Sendable, Equatable {
    public enum Shape: Sendable { case fourByThree, sixteenByNine }
    public enum ScanSource: Sendable { case stream, content, user }
    public enum AudioCodec: Sendable { case ac3, mpegLayer2, lpcm }

    public struct Audio: Sendable, Equatable {
        public var codec: AudioCodec
        public var sampleRate: Int
        public var channels: Int
        public var bitsPerSample: Int
    }

    public var width: Int
    public var height: Int
    public var frameRate: RustTime
    public var duration: RustTime
    public var shape: Shape
    public var scan: RustConfiguration.Scan
    public var scanSource: ScanSource
    public var audio: Audio?
    public var usesRepeatFirstField: Bool

    init(_ raw: TlClipInfo) {
        width = raw.width
        height = raw.height
        frameRate = RustTime(raw.frame_rate)
        duration = RustTime(raw.duration)
        shape = raw.shape == UInt32(TL_SHAPE_FOUR_BY_THREE) ? .fourByThree : .sixteenByNine
        scan = switch Int32(raw.scan) {
        case TL_SCAN_TOP_FIRST: .topFirst
        case TL_SCAN_BOTTOM_FIRST: .bottomFirst
        default: .progressive
        }
        scanSource = switch Int32(raw.scan_source) {
        case TL_SCAN_SOURCE_STREAM: .stream
        case TL_SCAN_SOURCE_CONTENT: .content
        default: .user
        }
        let codec: AudioCodec? = switch Int32(raw.audio_codec) {
        case TL_AUDIO_AC3: .ac3
        case TL_AUDIO_MPEG_LAYER2: .mpegLayer2
        case TL_AUDIO_LPCM: .lpcm
        default: nil
        }
        audio = codec.map {
            Audio(
                codec: $0, sampleRate: Int(raw.audio_sample_rate), channels: Int(raw.audio_channels),
                bitsPerSample: Int(raw.audio_bits_per_sample))
        }
        usesRepeatFirstField = raw.uses_repeat_first_field
    }
}

private final class FileBox: Sendable {
    let descriptor: Int32
    let length: UInt64

    init(_ url: URL) throws {
        let opened = url.withUnsafeFileSystemRepresentation { path in
            path.map { open($0, O_RDONLY | O_CLOEXEC) } ?? -1
        }
        var status = stat()
        guard opened >= 0, fstat(opened, &status) == 0, status.st_size >= 0 else {
            if opened >= 0 { close(opened) }
            throw RustFailure(kind: .readFailed, message: "cannot open \(url.lastPathComponent)")
        }
        descriptor = opened
        length = UInt64(status.st_size)
    }

    deinit {
        close(descriptor)
    }

    var source: TlSource {
        TlSource(
            context: Unmanaged.passRetained(self).toOpaque(), length: length,
            read: { context, offset, target, count in
                let failed = Int(bitPattern: UInt.max)
                guard let context, let target, let offset = off_t(exactly: offset) else { return failed }
                let box = Unmanaged<FileBox>.fromOpaque(context).takeUnretainedValue()
                let read = pread(box.descriptor, target, count, offset)
                return read < 0 ? failed : read
            },
            release: { context in
                guard let context else { return }
                Unmanaged<FileBox>.fromOpaque(context).release()
            })
    }
}

public final class RustRecording: Sendable {
    nonisolated(unsafe) let handle: OpaquePointer

    public init(urls: [URL]) throws {
        try RustFailure.checkVersion()
        guard !urls.isEmpty, urls.count <= Int(TL_MAXIMUM_PARTS) else {
            throw RustFailure(kind: .invalidArgument, message: "no recording parts")
        }
        let files = try urls.map(FileBox.init)
        let sources = files.map(\.source)
        var opened: OpaquePointer?
        try RustFailure.check(tl_recording_open(sources, sources.count, &opened))
        guard let opened else { throw RustFailure(kind: .unreadable, message: "no recording") }
        handle = opened
    }

    deinit {
        tl_recording_close(handle)
    }

    public static func probe(_ url: URL) throws -> RustClipInfo {
        try RustFailure.checkVersion()
        var source = try FileBox(url).source
        var info = TlClipInfo()
        try RustFailure.check(tl_probe(&source, &info))
        return RustClipInfo(info)
    }

    public func info() throws -> RustClipInfo {
        var info = TlClipInfo()
        try RustFailure.check(tl_recording_info(handle, &info))
        return RustClipInfo(info)
    }
}
