// SPDX-License-Identifier: AGPL-3.0-only

import Testing

@testable import TemperlineAnalysis

struct ColourLiftTests {
    @Test(arguments: [(SceneKind.portrait, 1), (SceneKind.forest, 0), (SceneKind.indoor, 0)])
    func dullFootageGetsAClearColourLift(scene: SceneKind, faces: Int) {
        let statistics = ShotStatistics(
            noise: 0.004, colourfulness: 0.07, meanLuma: 0.35, faceCount: faces, sceneKind: scene)
        let colour = ColourDecider.correction(for: statistics).steps[0].colour
        #expect(colour > 1.17 && colour <= 1.25)
    }

    @Test func noisyFootageIsHeldBack() {
        let statistics = ShotStatistics(noise: 0.08, colourfulness: 0.07, meanLuma: 0.35, sceneKind: .indoor)
        #expect(ColourDecider.correction(for: statistics).steps[0].colour < 1.12)
    }
}
