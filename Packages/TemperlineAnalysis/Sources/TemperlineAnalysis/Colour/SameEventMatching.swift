// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

public struct EventClip: Sendable, Equatable {
    public var correction: ShotCorrection
    public var recordedAt: Date
    public var sceneKind: SceneKind

    public init(correction: ShotCorrection, recordedAt: Date, sceneKind: SceneKind) {
        self.correction = correction
        self.recordedAt = recordedAt
        self.sceneKind = sceneKind
    }
}

public enum SameEventMatching {
    public static let window: TimeInterval = 600
    public static let pull: Float = 0.3

    public static func harmonize(_ clips: [EventClip]) -> [EventClip] {
        clips.enumerated().map { entry in
            let neighbours = clips.enumerated().filter { other in
                other.offset != entry.offset
                    && other.element.sceneKind == entry.element.sceneKind
                    && abs(other.element.recordedAt.timeIntervalSince(entry.element.recordedAt)) <= window
            }.map { $0.element.correction }
            guard !neighbours.isEmpty else { return entry.element }
            var result = entry.element
            result.correction = pulled(entry.element.correction, towards: neighbours)
            return result
        }
    }

    static func pulled(_ correction: ShotCorrection, towards others: [ShotCorrection]) -> ShotCorrection {
        guard !others.isEmpty else { return correction }
        var steps: [ColourValues] = []
        for index in correction.steps.indices {
            let matching = others.map { other in
                other.steps[min(index, other.steps.count - 1)]
            }
            let mean = averageValues(matching)
            steps.append(correction.steps[index].blended(with: mean, amount: pull))
        }
        var result = correction
        result.steps = steps
        result.reason.insert(.sameEventMatched)
        return result
    }

    static func averageValues(_ values: [ColourValues]) -> ColourValues {
        guard !values.isEmpty else { return .identity }
        var total = ColourValues(gamma: 0, contrast: 0, colour: 0)
        for value in values {
            total.black += value.black
            total.white += value.white
            total.gamma += value.gamma
            total.contrast += value.contrast
            total.colour += value.colour
            total.shadowTint += value.shadowTint
            total.midTint += value.midTint
            total.highlightTint += value.highlightTint
        }
        let count = Float(values.count)
        total.black /= count
        total.white /= count
        total.gamma /= count
        total.contrast /= count
        total.colour /= count
        total.shadowTint /= count
        total.midTint /= count
        total.highlightTint /= count
        return total
    }
}
