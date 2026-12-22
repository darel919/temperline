// SPDX-License-Identifier: AGPL-3.0-only

import Testing

@testable import TemperlineAnalysis

struct SceneCutDetectorTests {
    @Test func findsACutBetweenBlackAndWhite() {
        let frames = (0..<10).map { index in
            uniformFrame(luma: index < 5 ? 16 : 235, time: index)
        }
        let shots = SceneCutDetector.shots(frames: frames)
        #expect(shots == [0..<5, 5..<10])
    }

    @Test func steadyFootageIsOneShot() {
        let frames = (0..<8).map { index in
            uniformFrame(luma: UInt8(100 + index), time: index)
        }
        #expect(SceneCutDetector.shots(frames: frames) == [0..<8])
    }

    @Test func emptyInputHasNoShots() {
        #expect(SceneCutDetector.shots(frames: []).isEmpty)
    }

    @Test func cutsAtEveryChangeWhenThresholdIsZero() {
        let frames = [uniformFrame(luma: 16), uniformFrame(luma: 128), uniformFrame(luma: 235)]
        #expect(SceneCutDetector.shots(frames: frames, threshold: 0).count == 3)
    }
}
