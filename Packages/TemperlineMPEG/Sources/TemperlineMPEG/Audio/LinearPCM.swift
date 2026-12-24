// SPDX-License-Identifier: AGPL-3.0-only

enum LinearPCM {
    static let headerBytes = 7

    static func info(_ header: ArraySlice<UInt8>) -> AudioInfo? {
        guard header.count >= headerBytes else { return nil }
        let descriptor = header[header.startIndex + 5]
        let bits = [16, 20, 24, 0][Int(descriptor >> 6)]
        let rate = [48000, 96000, 44100, 32000][Int(descriptor >> 4 & 3)]
        guard bits != 0 else { return nil }
        return AudioInfo(codec: .lpcm, sampleRate: rate, channels: Int(descriptor & 7) + 1, bitsPerSample: bits)
    }

    static func groupSamples(_ info: AudioInfo) -> Int {
        info.channels == 1 ? 2 : 4
    }

    static func groupBytes(_ info: AudioInfo) -> Int {
        if info.bitsPerSample == 16 { return info.channels * 2 }
        var samples = groupSamples(info)
        while !samples.isMultiple(of: info.channels) { samples += groupSamples(info) }
        return samples * info.bitsPerSample / 8
    }

    static func unpack(_ data: ArraySlice<UInt8>, info: AudioInfo) -> [UInt8] {
        let bytes = Array(data)
        if info.bitsPerSample == 16 {
            var output = bytes
            for index in stride(from: 0, to: output.count - 1, by: 2) { output.swapAt(index, index + 1) }
            return output
        }
        let samples = groupSamples(info)
        let group = samples * info.bitsPerSample / 8
        var output: [UInt8] = []
        output.reserveCapacity(bytes.count / group * samples * 3)
        for start in stride(from: 0, through: bytes.count - group, by: group) {
            for sample in 0..<samples {
                let high = bytes[start + sample * 2]
                let middle = bytes[start + sample * 2 + 1]
                let tail = start + samples * 2
                var low: UInt8 = 0
                if info.bitsPerSample == 24 {
                    low = bytes[tail + sample]
                } else {
                    let shared = bytes[tail + sample / 2]
                    low = sample % 2 == 0 ? shared & 0xF0 : shared << 4
                }
                output.append(contentsOf: [low, middle, high])
            }
        }
        return output
    }
}
