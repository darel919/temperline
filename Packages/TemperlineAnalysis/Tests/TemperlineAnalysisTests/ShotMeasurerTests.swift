// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineMPEG
import Testing

@testable import TemperlineAnalysis

struct ShotMeasurerTests {
    @Test func flatFrameHasMatchingPercentiles() {
        let statistics = ShotMeasurer.measure(frames: [uniformFrame(luma: 128)], scene: .unknown)
        #expect(abs(statistics.brightness.p50 - 128.0 / 255) < 0.01)
        #expect(abs(statistics.brightness.p5 - 128.0 / 255) < 0.01)
        #expect(abs(statistics.brightness.p95 - 128.0 / 255) < 0.01)
        #expect(abs(statistics.meanLuma - 128.0 / 255) < 0.01)
    }

    @Test func percentilesAreOrdered() {
        let statistics = ShotMeasurer.measure(frames: [gradientFrame(), gradientFrame(time: 1)], scene: .unknown)
        #expect(statistics.brightness.p0_5 <= statistics.brightness.p5)
        #expect(statistics.brightness.p5 <= statistics.brightness.p50)
        #expect(statistics.brightness.p50 <= statistics.brightness.p95)
        #expect(statistics.brightness.p95 <= statistics.brightness.p99_5)
    }

    @Test func monochromeFramesAreRecognised() {
        let statistics = ShotMeasurer.measure(frames: [gradientFrame()], scene: .unknown)
        #expect(statistics.isMonochrome)
        #expect(statistics.colourfulness < 0.02)
    }

    @Test func colourFramesAreNotMonochrome() {
        let statistics = ShotMeasurer.measure(frames: [gradientFrame(cb: 100, cr: 150)], scene: .unknown)
        #expect(!statistics.isMonochrome)
        #expect(statistics.colourfulness > 0.02)
    }

    @Test func greenCastInNearGreyIsMeasured() {
        let frames = (0..<4).map { gradientFrame(cb: 122, cr: 120, time: $0) }
        let statistics = ShotMeasurer.measure(frames: frames, scene: .unknown)
        #expect(statistics.midTint.x < -0.01)
        #expect(statistics.midTint.y < -0.02)
    }

    @Test func blackBordersAreIgnored() {
        let statistics = ShotMeasurer.measure(frames: [borderedFrame(luma: 128, border: 8)], scene: .unknown)
        #expect(statistics.brightness.p5 > 0.4)
        #expect(statistics.brightness.p50 > 0.4)
    }

    @Test func quarterTintsFindDriftAcrossTheShot() {
        let frames = [
            gradientFrame(cb: 122, cr: 120, time: 0),
            gradientFrame(cb: 122, cr: 120, time: 1),
            gradientFrame(cb: 134, cr: 136, time: 2),
            gradientFrame(cb: 134, cr: 136, time: 3),
        ]
        let statistics = ShotMeasurer.measure(frames: frames, scene: .unknown)
        #expect(statistics.quarterTints.count == 4)
        #expect(statistics.quarterTints[0].y < 0)
        #expect(statistics.quarterTints[3].y > 0)
    }

    @Test func aTenSecondShotIsMeasuredInSections() {
        let frames = (0..<5).map { gradientFrame(time: $0 * 2) }
        #expect(ShotMeasurer.measure(frames: frames, scene: .unknown).sections.count == 4)
    }

    @Test func sceneHintsFlowIntoStatistics() {
        let skin = SIMD2<Float>(-0.05, 0.08)
        let scene = SceneHints(
            sceneKind: .portrait,
            labels: ["portrait"],
            faceCount: 2,
            hasPeople: true,
            skinTint: skin
        )
        let statistics = ShotMeasurer.measure(frames: [gradientFrame()], scene: scene)
        #expect(statistics.sceneKind == .portrait)
        #expect(statistics.faceCount == 2)
        #expect(statistics.hasPeople)
        #expect(statistics.skinTint == skin)
        #expect(statistics.sceneLabels == ["portrait"])
    }

    @Test func frameCountAndDurationAreReported() {
        let frames = (0..<5).map { uniformFrame(luma: 100, time: $0) }
        let statistics = ShotMeasurer.measure(frames: frames, scene: .unknown)
        #expect(statistics.frameCount == 5)
        #expect(abs(statistics.duration - 4.0 / 25) < 0.001)
    }

    @Test func emptyFramesGiveEmptyStatistics() {
        let statistics = ShotMeasurer.measure(frames: [], scene: .unknown)
        #expect(statistics.frameCount == 0)
        #expect(statistics.brightness.p50 == 0)
        #expect(statistics.midTint == .zero)
    }

    @Test func statisticsRoundTripThroughCodable() throws {
        let statistics = ShotMeasurer.measure(frames: [gradientFrame(cb: 122, cr: 120)], scene: .unknown)
        let data = try JSONEncoder().encode(statistics)
        let decoded = try JSONDecoder().decode(ShotStatistics.self, from: data)
        #expect(decoded == statistics)
    }

    private func gradientFrame(cb: UInt8 = 128, cr: UInt8 = 128, time: Int = 0) -> VideoFrame {
        let plane = makePlane(width: 64, height: 48) { x, y in
            UInt8(clamping: (x * 4 + y * 2) % 256)
        }
        return makeFrame(luma: plane, cb: cb, cr: cr, time: time)
    }
}

struct TintScaleTests {
    @Test func aThreeLevelCastMeasuresAsThreeLevels() {
        let plane = makePlane(width: 64, height: 48) { x, _ in UInt8(100 + x % 32) }
        let statistics = ShotMeasurer.measure(frames: [makeFrame(luma: plane, cb: 131, cr: 126)], scene: SceneHints())
        #expect(abs(statistics.midTint.x - 3.0 / 255) < 0.0001)
        #expect(abs(statistics.midTint.y + 2.0 / 255) < 0.0001)
    }
}
