// SPDX-License-Identifier: AGPL-3.0-only

import TemperlineAnalysis
import TemperlineMPEG

struct ShotBoundary: Equatable {
    var start: Double
    var continuous: Bool

    private static let frameLimit = 120

    static func between(_ earlier: Double, and later: Double, in file: MediaFile) throws -> ShotBoundary {
        var reader = file.video(from: Rational(Int64(earlier * 90_000), 90_000))
        var frames: [VideoFrame] = []
        while frames.count < frameLimit, let frame = try reader.next() {
            if frame.presentationTime.seconds < earlier { continue }
            frames.append(frame)
            if frame.presentationTime.seconds >= later { break }
        }
        let ranges = SceneCutDetector.shots(frames: frames)
        guard ranges.count > 1, let cut = ranges.last else {
            return ShotBoundary(start: (earlier + later) / 2, continuous: true)
        }
        return ShotBoundary(start: frames[cut.lowerBound].presentationTime.seconds, continuous: false)
    }
}
