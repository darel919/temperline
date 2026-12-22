// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineMPEG

struct Scores {
    var peakSignalToNoise = 0.0
    var flicker = 0.0

    static let skippedEnds = 8

    static func measure(_ output: [Plane], _ original: [Plane]) -> Scores {
        let count = min(output.count, original.count)
        var scores = Scores()
        var scored = 0
        for index in skippedEnds..<max(skippedEnds, count - skippedEnds) {
            var squared = 0.0
            var temporal = 0.0
            let current = output[index].samples
            let truth = original[index].samples
            let previous = output[index - 1].samples
            let previousTruth = original[index - 1].samples
            for offset in 0..<truth.count {
                let error = Double(current[offset]) - Double(truth[offset])
                let change = error - (Double(previous[offset]) - Double(previousTruth[offset]))
                squared += error * error
                temporal += change * change
            }
            let samples = Double(truth.count)
            scores.peakSignalToNoise += 10 * log10(255 * 255 / max(squared / samples, 1e-9))
            scores.flicker += (temporal / samples).squareRoot()
            scored += 1
        }
        scores.peakSignalToNoise /= Double(max(scored, 1))
        scores.flicker /= Double(max(scored, 1))
        return scores
    }
}
