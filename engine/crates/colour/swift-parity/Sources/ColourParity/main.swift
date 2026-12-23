// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineAnalysis
import TemperlineMPEG

func plane(_ width: Int, _ height: Int, _ sample: (Int, Int) -> UInt8) -> Plane {
    var samples = [UInt8](repeating: 0, count: width * height)
    for y in 0..<height {
        for x in 0..<width {
            samples[y * width + x] = sample(x, y)
        }
    }
    return Plane(width: width, height: height, samples: samples)
}

func frame(_ luma: Plane, cb: UInt8, cr: UInt8, time: Int) -> VideoFrame {
    let width = max(luma.width / 2, 1)
    let height = max(luma.height / 2, 1)
    return VideoFrame(
        luma: luma,
        cb: Plane(width: width, height: height, fill: cb),
        cr: Plane(width: width, height: height, fill: cr),
        presentationTime: Rational(Int64(time), 25),
        topFieldFirst: true
    )
}

func uniform(_ luma: UInt8, time: Int) -> VideoFrame {
    frame(Plane(width: 64, height: 48, fill: luma), cb: 128, cr: 128, time: time)
}

func gradient(cb: UInt8, cr: UInt8, time: Int) -> VideoFrame {
    frame(plane(64, 48) { x, y in UInt8(clamping: (x * 4 + y * 2) % 256) }, cb: cb, cr: cr, time: time)
}

func pair(_ value: SIMD2<Float>) -> [Double] {
    [Double(value.x), Double(value.y)]
}

func colourValues(_ values: ColourValues) -> [String: Any] {
    [
        "black": Double(values.black),
        "white": Double(values.white),
        "gamma": Double(values.gamma),
        "contrast": Double(values.contrast),
        "colour": Double(values.colour),
        "shadow": pair(values.shadowTint),
        "mid": pair(values.midTint),
        "highlight": pair(values.highlightTint),
    ]
}

func decision(_ name: String, _ statistics: ShotStatistics) -> [String: Any] {
    let correction = ColourDecider.correction(for: statistics)
    return [
        "name": name,
        "confidence": Double(correction.confidence),
        "reason": Int(correction.reason.rawValue),
        "steps": correction.steps.map(colourValues),
    ]
}

func measurement(_ name: String, _ frames: [VideoFrame]) -> [String: Any] {
    let statistics = ShotMeasurer.measure(frames: frames, scene: .unknown)
    let brightness = statistics.brightness
    return [
        "name": name,
        "brightness": [brightness.p0_5, brightness.p5, brightness.p50, brightness.p95, brightness.p99_5].map(Double.init),
        "clippedShare": Double(statistics.clippedShare),
        "noise": Double(statistics.noise),
        "colourfulness": Double(statistics.colourfulness),
        "meanLuma": Double(statistics.meanLuma),
        "shadow": pair(statistics.shadowTint),
        "mid": pair(statistics.midTint),
        "highlight": pair(statistics.highlightTint),
        "quarters": statistics.quarterTints.map(pair),
        "sections": statistics.sections.count,
        "isMonochrome": statistics.isMonochrome,
        "frameCount": statistics.frameCount,
        "duration": statistics.duration,
    ]
}

func tableSamples(_ table: ColourTable) -> [[Double]] {
    var samples: [[Double]] = []
    for cr in stride(from: 0, through: 32, by: 8) {
        for cb in stride(from: 0, through: 32, by: 8) {
            for y in stride(from: 0, through: 32, by: 8) {
                let output = table[y, cb, cr]
                samples.append([Double(y), Double(cb), Double(cr), Double(output.x), Double(output.y), Double(output.z)])
            }
        }
    }
    return samples
}

let warm = SIMD2<Float>(-0.03, 0.03)
let dullBrightness = BrightnessPercentiles(p0_5: 0.2, p5: 0.3, p50: 0.25, p95: 0.6, p99_5: 0.7)
let dullPortrait = ShotStatistics(
    brightness: dullBrightness,
    clippedShare: 0.03,
    noise: 0.004,
    colourfulness: 0.07,
    meanLuma: 0.35,
    shadowTint: SIMD2(-0.03, -0.03),
    midTint: SIMD2(-0.03, -0.03),
    highlightTint: SIMD2(-0.02, -0.01),
    skinTint: SIMD2(-0.05, 0.08),
    faceCount: 1,
    hasPeople: true,
    sceneKind: .portrait
)
let dim = ToneStatistics(
    brightness: BrightnessPercentiles(p0_5: 0.08, p5: 0.1, p50: 0.2, p95: 0.5, p99_5: 0.6),
    meanLuma: 0.2
)

let decisions = [
    decision("neutral", ShotStatistics()),
    decision("dullPortrait", dullPortrait),
    decision("drifting", ShotStatistics(
        shadowTint: SIMD2(0.01, 0), midTint: SIMD2(0.01, 0), highlightTint: SIMD2(0.01, 0),
        quarterTints: [SIMD2(0.03, 0), SIMD2(-0.03, 0), SIMD2(0.03, 0), SIMD2(-0.03, 0)]
    )),
    decision("nightShot", ShotStatistics(isNightShot: true)),
    decision("sunset", ShotStatistics(shadowTint: warm, midTint: warm, highlightTint: warm, sceneKind: .sunset)),
    decision("brightening", ShotStatistics(sections: [dim, dim, ToneStatistics(), ToneStatistics()])),
]

let measurements = [
    measurement("greyCast", (0..<4).map { gradient(cb: 122, cr: 120, time: $0) }),
    measurement("uniform", (0..<5).map { uniform(100, time: $0) }),
]

let tables = [
    ["name": "castMid", "samples": tableSamples(ColourTable.bake(
        values: ColourValues(midTint: SIMD2(-0.03, -0.03)),
        manual: ManualAdjustment(autoColour: true)
    ))],
    ["name": "dullPortraitManual", "samples": tableSamples(ColourTable.bake(
        values: ColourDecider.correction(for: dullPortrait).primary,
        manual: ManualAdjustment(autoColour: true, amount: 0.8, brightness: 0.2, contrast: -0.1, warmth: 0.5, colour: 0.3)
    ))],
]

let changes = ColourDecider.correction(for: dullPortrait).primary.changes(amount: 100).map { change in
    ["kind": "\(change.kind)", "percent": change.percent] as [String: Any]
}

let clipBlacks: [Float] = [-9, 0, -3]
let clipMinutes: [Double] = [0, 2, 4]
let clips = (0..<3).map { index in
    EventClip(
        correction: ShotCorrection(
            steps: [ColourValues(black: clipBlacks[index])],
            confidence: 1,
            reason: []
        ),
        recordedAt: Date(timeIntervalSince1970: 1_000_000 + clipMinutes[index] * 60),
        sceneKind: .indoor
    )
}
let harmonized: [[String: Any]] = SameEventMatching.harmonize(clips).map { clip in
    var entry = colourValues(clip.correction.primary)
    entry["reason"] = Int(clip.correction.reason.rawValue)
    return entry
}

let cutFrames = (0..<10).map { uniform($0 < 5 ? 16 : 235, time: $0) }
let shots = SceneCutDetector.shots(frames: cutFrames, threshold: SceneCutDetector.defaultThreshold)
    .map { [$0.lowerBound, $0.upperBound] }

let root: [String: Any] = [
    "decisions": decisions,
    "measurements": measurements,
    "tables": tables,
    "changes": changes,
    "harmonized": harmonized,
    "shots": shots,
]
let data = try JSONSerialization.data(withJSONObject: root, options: [.sortedKeys, .prettyPrinted])
print(String(decoding: data, as: UTF8.self))
