// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

public struct ColourChange: Sendable, Equatable {
    public enum Kind: Sendable, CaseIterable {
        case blacks, highlights, shadows, contrast, colour, warmth, greenTint, magentaTint
    }

    public let kind: Kind
    public let percent: Double
}

extension ColourValues {
    public func changes(amount: Double) -> [ColourChange] {
        let applied = scaled(by: Float(min(max(amount / 100, 0), 1.5)))
        let slider: Float = 0.02
        let green = ToneMath.dot(applied.midTint, ColourDecider.greenAxis) / (slider * Float(2).squareRoot())
        let percentages: [(ColourChange.Kind, Float)] = [
            (.blacks, applied.black / 255),
            (.highlights, applied.white / 255),
            (.shadows, 1 - applied.gamma),
            (.contrast, applied.contrast - 1),
            (.colour, applied.colour - 1),
            (.warmth, (applied.midTint.x - applied.midTint.y) / 2 / slider),
            (.greenTint, -max(green, 0)),
            (.magentaTint, min(green, 0)),
        ]
        return percentages.compactMap { kind, share in
            let percent = (Double(share) * 100).rounded()
            return percent == 0 ? nil : ColourChange(kind: kind, percent: percent)
        }
    }
}
