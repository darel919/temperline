// SPDX-License-Identifier: AGPL-3.0-only

import simd

enum ColourLimits {
    static let blackDown: Float = 14
    static let whiteUp: Float = 22
    static let gamma: ClosedRange<Float> = 0.85...1.12
    static let contrast: ClosedRange<Float> = 1...1.12
    static let colour: ClosedRange<Float> = 1...1.25
    static let tintMagnitude: Float = 0.05
    static let newlyClippedShare: Double = 0.005
    static let noiseIncrease: Double = 1.15
    static let healthyColourfulness: Double = 0.6
}

enum Protection: Equatable {
    case none
    case warmScene
    case night
    case uniformScene
    case monochrome
    case nightShot
    case unsure

    init(_ statistics: ShotStatistics) {
        if statistics.isNightShot {
            self = .nightShot
        } else if statistics.isMonochrome {
            self = .monochrome
        } else {
            self = Protection(scene: statistics.sceneKind)
        }
    }

    var allowsCastCorrection: Bool {
        switch self {
        case .uniformScene, .monochrome, .nightShot: false
        case .none, .warmScene, .night, .unsure: true
        }
    }

    func drift(_ delta: SIMD2<Float>) -> SIMD2<Float> {
        switch self {
        case .warmScene: ColourDecider.greenOnly(delta)
        case .unsure: delta * 0.5
        case .none, .night: delta
        case .uniformScene, .monochrome, .nightShot: .zero
        }
    }

    init(scene: SceneKind) {
        switch scene {
        case .sunset, .candlelight, .stage, .neon, .fireworks:
            self = .warmScene
        case .night:
            self = .night
        case .snow, .fog, .water, .forest:
            self = .uniformScene
        case .monochrome:
            self = .monochrome
        case .nightShot:
            self = .nightShot
        case .unsure:
            self = .unsure
        case .daylight, .indoor, .portrait:
            self = .none
        }
    }
}

extension ColourDecider {
    static func applyProtection(_ values: inout ColourValues, _ statistics: ShotStatistics) {
        switch Protection(statistics) {
        case .none:
            break
        case .warmScene:
            applyWarmScene(&values)
        case .night:
            applyNight(&values)
        case .uniformScene:
            removeTints(&values)
        case .monochrome:
            applyNoColour(&values)
        case .nightShot:
            applyNightShot(&values)
        case .unsure:
            applyUnsure(&values)
        }
        if statistics.faceCount > 0 {
            values.colour = 1 + (values.colour - 1) * 0.9
        }
    }

    static func applyWarmScene(_ values: inout ColourValues) {
        values.shadowTint = greenOnly(values.shadowTint)
        values.midTint = greenOnly(values.midTint)
        values.highlightTint = greenOnly(values.highlightTint)
        values.white = 0
        values.gamma = 1
        values.contrast = 1 + (values.contrast - 1) * 0.5
        values.colour = 1 + (values.colour - 1) * 0.5
    }

    static func applyNight(_ values: inout ColourValues) {
        values.gamma = 1 + (values.gamma - 1) * 0.25
        values.white = 0
        values.colour = 1 + (values.colour - 1) * 0.5
    }

    static func removeTints(_ values: inout ColourValues) {
        values.shadowTint = .zero
        values.midTint = .zero
        values.highlightTint = .zero
    }

    static func applyNoColour(_ values: inout ColourValues) {
        removeTints(&values)
        values.colour = 1
    }

    static func applyNightShot(_ values: inout ColourValues) {
        applyNoColour(&values)
        values.black = 0
        values.white = 0
        values.gamma = 1
        values.contrast = max(values.contrast, 1.03)
    }

    static func applyUnsure(_ values: inout ColourValues) {
        values.black *= 0.5
        values.white *= 0.5
        values.gamma = 1 + (values.gamma - 1) * 0.5
        values.shadowTint *= 0.5
        values.midTint *= 0.5
        values.highlightTint *= 0.5
    }

    static func greenOnly(_ tint: SIMD2<Float>) -> SIMD2<Float> {
        greenAxis * ToneMath.dot(tint, greenAxis)
    }

    static func clamped(_ values: ColourValues) -> ColourValues {
        var result = values
        result.black = finite(result.black, fallback: 0)
        result.white = finite(result.white, fallback: 0)
        result.gamma = finite(result.gamma, fallback: 1)
        result.contrast = finite(result.contrast, fallback: 1)
        result.colour = finite(result.colour, fallback: 1)
        result.black = min(max(result.black, -ColourLimits.blackDown), 0)
        result.white = min(max(result.white, 0), ColourLimits.whiteUp)
        result.gamma = min(max(result.gamma, ColourLimits.gamma.lowerBound), ColourLimits.gamma.upperBound)
        result.contrast = min(max(result.contrast, ColourLimits.contrast.lowerBound), ColourLimits.contrast.upperBound)
        result.colour = min(max(result.colour, ColourLimits.colour.lowerBound), ColourLimits.colour.upperBound)
        result.shadowTint = ToneMath.clampTint(result.shadowTint, limit: ColourLimits.tintMagnitude)
        result.midTint = ToneMath.clampTint(result.midTint, limit: ColourLimits.tintMagnitude)
        result.highlightTint = ToneMath.clampTint(result.highlightTint, limit: ColourLimits.tintMagnitude)
        return result
    }

    static func finite(_ value: Float, fallback: Float) -> Float {
        value.isFinite ? value : fallback
    }

    static func withinLimits(_ values: ColourValues) -> Bool {
        values.black >= -ColourLimits.blackDown && values.black <= 0
            && values.white >= 0 && values.white <= ColourLimits.whiteUp
            && ColourLimits.gamma.contains(values.gamma)
            && ColourLimits.contrast.contains(values.contrast)
            && ColourLimits.colour.contains(values.colour)
            && ToneMath.magnitude(values.shadowTint) <= ColourLimits.tintMagnitude + 1e-5
            && ToneMath.magnitude(values.midTint) <= ColourLimits.tintMagnitude + 1e-5
            && ToneMath.magnitude(values.highlightTint) <= ColourLimits.tintMagnitude + 1e-5
    }
}
