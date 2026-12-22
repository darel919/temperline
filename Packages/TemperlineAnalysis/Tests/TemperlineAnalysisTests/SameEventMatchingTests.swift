// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import Testing
import simd

@testable import TemperlineAnalysis

struct SameEventMatchingTests {
    private let base = Date(timeIntervalSince1970: 1_000_000)

    @Test func nearbySameKindClipsPullThirtyPercent() {
        let first = clip(black: -10, minutes: 0, kind: .daylight)
        let second = clip(black: -2, minutes: 5, kind: .daylight)
        let result = SameEventMatching.harmonize([first, second])
        #expect(abs(result[0].correction.steps[0].black - (-7.6)) < 0.01)
        #expect(abs(result[1].correction.steps[0].black - (-4.4)) < 0.01)
        #expect(result[0].correction.reason.contains(.sameEventMatched))
    }

    @Test func distantClipsStayUntouched() {
        let first = clip(black: -10, minutes: 0, kind: .daylight)
        let second = clip(black: -2, minutes: 11, kind: .daylight)
        let result = SameEventMatching.harmonize([first, second])
        #expect(result[0].correction.steps[0].black == -10)
        #expect(result[1].correction.steps[0].black == -2)
        #expect(!result[0].correction.reason.contains(.sameEventMatched))
    }

    @Test func differentSceneKindsStayUntouched() {
        let first = clip(black: -10, minutes: 0, kind: .daylight)
        let second = clip(black: -2, minutes: 1, kind: .night)
        let result = SameEventMatching.harmonize([first, second])
        #expect(result[0].correction.steps[0].black == -10)
        #expect(result[1].correction.steps[0].black == -2)
    }

    @Test func clusterAverageUsesAllNeighbours() {
        let clips = [
            clip(black: -9, minutes: 0, kind: .indoor),
            clip(black: 0, minutes: 2, kind: .indoor),
            clip(black: -3, minutes: 4, kind: .indoor),
        ]
        let result = SameEventMatching.harmonize(clips)
        #expect(abs(result[0].correction.steps[0].black - (-6.75)) < 0.01)
        #expect(abs(result[1].correction.steps[0].black - (-1.8)) < 0.01)
    }

    private func clip(black: Float, minutes: Double, kind: SceneKind) -> EventClip {
        EventClip(
            correction: ShotCorrection(steps: [ColourValues(black: black)], confidence: 1, reason: []),
            recordedAt: base.addingTimeInterval(minutes * 60),
            sceneKind: kind
        )
    }
}
