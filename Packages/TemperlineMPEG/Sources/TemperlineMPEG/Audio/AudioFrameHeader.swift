// SPDX-License-Identifier: AGPL-3.0-only

public struct AudioFrameHeader: Sendable, Equatable {
    public var bytes: Int
    public var samples: Int
    public var info: AudioInfo

    static func ac3(_ data: ArraySlice<UInt8>) -> AudioFrameHeader? {
        guard data.count >= 8 else { return nil }
        let b = Array(data.prefix(8))
        guard b[0] == 0x0B, b[1] == 0x77, b[5] >> 3 <= 10 else { return nil }
        let rateCode = Int(b[4] >> 6)
        let sizeCode = Int(b[4] & 0x3F)
        guard rateCode < 3, sizeCode < 38 else { return nil }
        let bitrates = [32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384, 448, 512, 576, 640]
        let bitrate = bitrates[sizeCode / 2]
        let words = [bitrate * 2, bitrate * 320 / 147 + sizeCode & 1, bitrate * 3][rateCode]
        let mode = Int(b[6] >> 5)
        var bit = 3
        if mode & 1 != 0 && mode != 1 { bit += 2 }
        if mode & 4 != 0 { bit += 2 }
        if mode == 2 { bit += 2 }
        let lowFrequency = (Int(b[6]) << 8 | Int(b[7])) >> (15 - bit) & 1
        let channels = [2, 1, 2, 3, 3, 4, 4, 5][mode] + lowFrequency
        let info = AudioInfo(codec: .ac3, sampleRate: [48000, 44100, 32000][rateCode], channels: channels)
        return AudioFrameHeader(bytes: words * 2, samples: 1536, info: info)
    }

    static func layer2(_ data: ArraySlice<UInt8>) -> AudioFrameHeader? {
        guard data.count >= 4 else { return nil }
        let b = Array(data.prefix(4))
        guard b[0] == 0xFF, b[1] & 0xFE == 0xFC else { return nil }
        let bitrateIndex = Int(b[2] >> 4)
        let rateIndex = Int(b[2] >> 2 & 3)
        guard (1...14).contains(bitrateIndex), rateIndex < 3 else { return nil }
        let bitrates = [32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384]
        let sampleRate = [44100, 48000, 32000][rateIndex]
        let padding = Int(b[2] >> 1 & 1)
        let channels = b[3] >> 6 == 3 ? 1 : 2
        let info = AudioInfo(codec: .mpegLayer2, sampleRate: sampleRate, channels: channels)
        return AudioFrameHeader(
            bytes: 144_000 * bitrates[bitrateIndex - 1] / sampleRate + padding, samples: 1152, info: info)
    }

    static func parse(_ data: ArraySlice<UInt8>, codec: AudioCodec) -> AudioFrameHeader? {
        codec == .ac3 ? ac3(data) : layer2(data)
    }
}
