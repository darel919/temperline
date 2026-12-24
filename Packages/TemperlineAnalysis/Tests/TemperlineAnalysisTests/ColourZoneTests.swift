// SPDX-License-Identifier: AGPL-3.0-only

import Testing

@testable import TemperlineAnalysis

struct ColourZoneTests {
    private let tint = SIMD2<Float>(0.03, -0.03)

    @Test func midTintDoesNotReachDisplayedWhite() {
        let mid = ColourTable.bake(values: ColourValues(midTint: tint), manual: .neutral)
        let shadow = ColourTable.bake(values: ColourValues(shadowTint: tint), manual: .neutral)
        #expect(mid[30, 16, 16] == shadow[30, 16, 16])
    }

    @Test func shadowTintLeavesDisplayedMidGreyAlone() {
        let grey = SIMD3<Float>(125.5 / 255, 128.0 / 255, 128.0 / 255)
        let tinted = ColourBake.transform(grey, values: ColourValues(shadowTint: tint))
        let plain = ColourBake.transform(grey, values: .identity)
        #expect(abs(tinted.y - plain.y) < 0.0001)
        #expect(abs(tinted.z - plain.z) < 0.0001)
    }

    @Test func shadowAndHighlightBandsSplitTheDisplayedRangeInThirds() {
        func bands(_ luma: UInt8) -> [Int] {
            let tally = FrameTally.tally(frame: uniformFrame(luma: luma), margins: .zero)
            return [tally.shadow.count, tally.mid.count, tally.highlight.count].map { min($0, 1) }
        }
        #expect(bands(16) == [1, 0, 0])
        #expect(bands(88) == [1, 0, 0])
        #expect(bands(89) == [0, 1, 0])
        #expect(bands(162) == [0, 1, 0])
        #expect(bands(163) == [0, 0, 1])
    }
}
