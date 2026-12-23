// SPDX-License-Identifier: AGPL-3.0-only

import Testing

@testable import TemperlineAnalysis

private func shown(_ code: Float, _ values: ColourValues) -> Float {
    ToneMath.tone(
        (code - 16) / 219, black: values.black, white: values.white, gamma: values.gamma, contrast: values.contrast)
}

@Test func aNightShotKeepsItsShadows() {
    let brightness = BrightnessPercentiles(
        p0_5: 26.0 / 255, p5: 26.0 / 255, p50: 28.0 / 255, p95: 51.0 / 255, p99_5: 160.0 / 255)
    let statistics = ShotStatistics(brightness: brightness, colourfulness: 0.015, meanLuma: 0.13, sceneKind: .night)
    let values = ColourDecider.correction(for: statistics).primary

    #expect(shown(26, values) >= (26.0 - 16) / 219 * 0.9)
    #expect(shown(28, values) >= (28.0 - 16) / 219 * 0.9)
}

@Test func footageAlreadyFillingVideoRangeIsNotStretched() {
    let brightness = BrightnessPercentiles(
        p0_5: 16.0 / 255, p5: 24.0 / 255, p50: 115.0 / 255, p95: 225.0 / 255, p99_5: 235.0 / 255)
    let values = ColourDecider.correction(for: ShotStatistics(brightness: brightness)).primary

    #expect(values.black == 0)
    #expect(values.white == 0)
}
