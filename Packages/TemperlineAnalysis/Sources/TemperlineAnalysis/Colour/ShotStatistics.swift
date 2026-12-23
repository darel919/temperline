// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import simd

public struct BrightnessPercentiles: Sendable, Equatable, Codable {
    public var p0_5: Float
    public var p5: Float
    public var p50: Float
    public var p95: Float
    public var p99_5: Float

    public init(p0_5: Float, p5: Float, p50: Float, p95: Float, p99_5: Float) {
        self.p0_5 = p0_5
        self.p5 = p5
        self.p50 = p50
        self.p95 = p95
        self.p99_5 = p99_5
    }

    public static let normal = BrightnessPercentiles(p0_5: 0.03, p5: 0.08, p50: 0.45, p95: 0.9, p99_5: 0.97)

    var displayed: BrightnessPercentiles {
        func shown(_ value: Float) -> Float { min(max((value * 255 - 16) / 219, 0), 1) }
        return BrightnessPercentiles(
            p0_5: shown(p0_5), p5: shown(p5), p50: shown(p50), p95: shown(p95), p99_5: shown(p99_5))
    }

    public var spread: Float {
        p95 - p5
    }

    public var all: [Float] {
        [p0_5, p5, p50, p95, p99_5]
    }
}

public struct ToneStatistics: Sendable, Equatable, Codable {
    public var brightness: BrightnessPercentiles
    public var clippedShare: Float
    public var noise: Float
    public var colourfulness: Float
    public var meanLuma: Float

    public init(
        brightness: BrightnessPercentiles = .normal,
        clippedShare: Float = 0,
        noise: Float = 0.02,
        colourfulness: Float = 0.1,
        meanLuma: Float = 0.45
    ) {
        self.brightness = brightness
        self.clippedShare = clippedShare
        self.noise = noise
        self.colourfulness = colourfulness
        self.meanLuma = meanLuma
    }
}

public struct ShotStatistics: Sendable, Equatable, Codable {
    public var brightness: BrightnessPercentiles
    public var clippedShare: Float
    public var noise: Float
    public var colourfulness: Float
    public var meanLuma: Float
    public var shadowTint: SIMD2<Float>
    public var midTint: SIMD2<Float>
    public var highlightTint: SIMD2<Float>
    public var quarterTints: [SIMD2<Float>]
    public var sections: [ToneStatistics]
    public var skinTint: SIMD2<Float>?
    public var faceCount: Int
    public var hasPeople: Bool
    public var sceneLabels: [String]
    public var sceneKind: SceneKind
    public var isMonochrome: Bool
    public var isNightShot: Bool
    public var frameCount: Int
    public var duration: Double
    public var recordedAt: Date?

    public init(
        brightness: BrightnessPercentiles = .normal,
        clippedShare: Float = 0,
        noise: Float = 0.02,
        colourfulness: Float = 0.1,
        meanLuma: Float = 0.45,
        shadowTint: SIMD2<Float> = .zero,
        midTint: SIMD2<Float> = .zero,
        highlightTint: SIMD2<Float> = .zero,
        quarterTints: [SIMD2<Float>] = [],
        skinTint: SIMD2<Float>? = nil,
        faceCount: Int = 0,
        hasPeople: Bool = false,
        sceneLabels: [String] = [],
        sceneKind: SceneKind = .daylight,
        isMonochrome: Bool = false,
        isNightShot: Bool = false,
        frameCount: Int = 0,
        duration: Double = 0,
        recordedAt: Date? = nil,
        sections: [ToneStatistics] = []
    ) {
        self.brightness = brightness
        self.clippedShare = clippedShare
        self.noise = noise
        self.colourfulness = colourfulness
        self.meanLuma = meanLuma
        self.shadowTint = shadowTint
        self.midTint = midTint
        self.highlightTint = highlightTint
        self.quarterTints = quarterTints
        self.skinTint = skinTint
        self.faceCount = faceCount
        self.hasPeople = hasPeople
        self.sceneLabels = sceneLabels
        self.sceneKind = sceneKind
        self.isMonochrome = isMonochrome
        self.isNightShot = isNightShot
        self.frameCount = frameCount
        self.duration = duration
        self.recordedAt = recordedAt
        self.sections = sections
    }

    public static let neutral = ShotStatistics()
}
