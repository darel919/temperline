// SPDX-License-Identifier: AGPL-3.0-only

public struct Raster: Sendable, Hashable, Codable {
    public let width: Int
    public let height: Int

    public init(width: Int, height: Int) {
        self.width = width
        self.height = height
    }

    public static let supported: Set<Raster> = [
        Raster(width: 720, height: 576), Raster(width: 704, height: 576),
        Raster(width: 720, height: 480), Raster(width: 704, height: 480),
        Raster(width: 352, height: 576), Raster(width: 352, height: 480),
    ]

    public var isPAL: Bool { height == 576 }
}

public enum DisplayShape: String, Sendable, Codable, CaseIterable {
    case fourByThree
    case sixteenByNine
}

public enum ScanType: String, Sendable, Codable, CaseIterable {
    case topFirst
    case bottomFirst
    case progressive
}

public enum ScanSource: String, Sendable, Codable {
    case stream
    case content
    case user
}

public enum AudioCodec: String, Sendable, Codable {
    case ac3
    case mpegLayer2
    case lpcm
}

public struct AudioInfo: Sendable, Hashable, Codable {
    public var codec: AudioCodec
    public var sampleRate: Int
    public var channels: Int
    public var bitsPerSample: Int

    public init(codec: AudioCodec, sampleRate: Int, channels: Int, bitsPerSample: Int = 16) {
        self.codec = codec
        self.sampleRate = sampleRate
        self.channels = channels
        self.bitsPerSample = bitsPerSample
    }
}

public struct ClipInfo: Sendable, Hashable, Codable {
    public var raster: Raster
    public var frameRate: Rational
    public var shape: DisplayShape
    public var scan: ScanType
    public var scanSource: ScanSource
    public var duration: Rational
    public var audio: AudioInfo?
    public var usesRepeatFirstField: Bool

    public init(
        raster: Raster, frameRate: Rational, shape: DisplayShape, scan: ScanType,
        scanSource: ScanSource, duration: Rational, audio: AudioInfo?, usesRepeatFirstField: Bool = false
    ) {
        self.raster = raster
        self.frameRate = frameRate
        self.shape = shape
        self.scan = scan
        self.scanSource = scanSource
        self.duration = duration
        self.audio = audio
        self.usesRepeatFirstField = usesRepeatFirstField
    }
}
