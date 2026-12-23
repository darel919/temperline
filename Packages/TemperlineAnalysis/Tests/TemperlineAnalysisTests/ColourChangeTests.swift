// SPDX-License-Identifier: AGPL-3.0-only

import Testing

@testable import TemperlineAnalysis

@Test func changesListOnlyWhatAutoColourActuallyMoves() {
    let values = ColourValues(black: -5.1, contrast: 1.06, colour: 1.2)

    #expect(values.changes(amount: 100).map(\.kind) == [.blacks, .contrast, .colour])
    #expect(values.changes(amount: 100).map(\.percent) == [-2, 6, 20])
    #expect(values.changes(amount: 50).map(\.percent) == [-1, 3, 10])
    #expect(values.changes(amount: 0).isEmpty)
}

@Test func removingACastReadsAsAWarmthAndTintChange() {
    let cooled = ColourValues(midTint: SIMD2(-0.01, 0.01)).changes(amount: 100)
    let lessGreen = ColourValues(midTint: SIMD2(-0.01, -0.01)).changes(amount: 100)

    #expect(cooled.map(\.kind) == [.warmth])
    #expect(cooled.map(\.percent) == [-50])
    #expect(lessGreen.map(\.kind) == [.greenTint])
    #expect(lessGreen.map(\.percent) == [-50])
}
