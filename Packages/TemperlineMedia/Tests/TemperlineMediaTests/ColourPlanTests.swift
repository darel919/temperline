// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineAnalysis
import TemperlineMPEG
import Testing

@testable import TemperlineMedia

struct ColourPlanTests {
    private func shot(start: Double, black: Float, continuous: Bool) -> PlannedShot {
        PlannedShot(
            start: start, duration: 10,
            correction: ShotCorrection(steps: [ColourValues(black: black)], confidence: 1, reason: []),
            continuous: continuous)
    }

    @Test func aChangeWithinOneTakeIsBlendedAndACutIsNot() {
        let plan = ColourPlan(shots: [
            shot(start: 0, black: -2, continuous: false),
            shot(start: 10, black: -6, continuous: true),
            shot(start: 20, black: -10, continuous: false),
        ])
        #expect(plan.values(at: 9).black == -2)
        #expect(abs(plan.values(at: 10).black - (-4)) < 0.01)
        #expect(plan.values(at: 11).black == -6)
        #expect(plan.values(at: 19.9).black == -6)
        #expect(plan.values(at: 20).black == -10)
    }
}

@Suite(.enabled(if: ffmpegPath != nil))
struct ShotBoundaryTests {
    @Test func onlyACutBetweenTheTwoSamplesCounts() throws {
        let directory = try scratch()
        defer { try? FileManager.default.removeItem(at: directory) }
        let url = directory.appending(path: "cut.mpg")
        try ffmpeg([
            "-f", "lavfi", "-i", "color=c=black:size=720x576:rate=25:duration=5",
            "-f", "lavfi", "-i", "color=c=white:size=720x576:rate=25:duration=5",
            "-filter_complex", "concat=n=2", "-target", "pal-dvd", url.path,
        ])
        let file = try MediaFile(url: url)
        let across = try ShotBoundary.between(4, and: 6, in: file)
        #expect(!across.continuous)
        #expect(abs(across.start - 5) < 0.1)
        #expect(try ShotBoundary.between(6, and: 8, in: file) == ShotBoundary(start: 7, continuous: true))
    }
}
