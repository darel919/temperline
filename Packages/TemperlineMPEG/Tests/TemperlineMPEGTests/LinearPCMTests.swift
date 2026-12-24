// SPDX-License-Identifier: AGPL-3.0-only

import Testing

@testable import TemperlineMPEG

struct LinearPCMTests {
    @Test(arguments: [1, 2, 4, 6, 8], [20, 24])
    func highBitDepthSamplesKeepTheirOrder(channels: Int, bits: Int) {
        let info = AudioInfo(codec: .lpcm, sampleRate: 48000, channels: channels, bitsPerSample: bits)
        let mask = bits == 24 ? 0xFFFFFF : 0xFFFFF0
        let samples = (0..<channels * 4).map { (0x123456 + $0 * 0x0A1B30) & mask }
        let packed = pack(samples, bits: bits, group: channels == 1 ? 2 : 4)
        #expect(packed.count % LinearPCM.groupBytes(info) == 0)
        let expected = samples.flatMap { [UInt8($0 & 0xFF), UInt8($0 >> 8 & 0xFF), UInt8($0 >> 16)] }
        #expect(LinearPCM.unpack(packed[...], info: info) == expected)
    }

    private func pack(_ samples: [Int], bits: Int, group: Int) -> [UInt8] {
        stride(from: 0, to: samples.count, by: group).flatMap { start in
            let words = Array(samples[start..<start + group])
            let high = words.flatMap { [UInt8($0 >> 16), UInt8($0 >> 8 & 0xFF)] }
            let low = bits == 24
                ? words.map { UInt8($0 & 0xFF) }
                : stride(from: 0, to: group, by: 2).map {
                    UInt8(words[$0] & 0xF0) | UInt8(words[$0 + 1] >> 4 & 0x0F)
                }
            return high + low
        }
    }
}
