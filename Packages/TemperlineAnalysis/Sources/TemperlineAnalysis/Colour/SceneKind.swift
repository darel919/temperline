// SPDX-License-Identifier: AGPL-3.0-only

public enum SceneKind: String, Sendable, Equatable, Codable, CaseIterable {
    case daylight
    case indoor
    case night
    case sunset
    case candlelight
    case stage
    case neon
    case fireworks
    case snow
    case fog
    case water
    case forest
    case portrait
    case monochrome
    case nightShot
    case unsure

    public init(labels: [String]) {
        let words = labels.map { $0.lowercased() }
        func matches(_ candidates: [String]) -> Bool {
            words.contains { word in candidates.contains { word.contains($0) } }
        }
        if matches(["nightshot", "night shot", "infrared"]) {
            self = .nightShot
        } else if matches(["sunset", "sunrise", "dusk", "golden hour"]) {
            self = .sunset
        } else if matches(["candle"]) {
            self = .candlelight
        } else if matches(["firework"]) {
            self = .fireworks
        } else if matches(["neon"]) {
            self = .neon
        } else if matches(["stage", "concert"]) {
            self = .stage
        } else if matches(["night", "dark"]) {
            self = .night
        } else if matches(["snow"]) {
            self = .snow
        } else if matches(["fog", "mist"]) {
            self = .fog
        } else if matches(["sea", "ocean", "beach", "water"]) {
            self = .water
        } else if matches(["forest", "tree", "greenery"]) {
            self = .forest
        } else if matches(["portrait", "face", "people", "person"]) {
            self = .portrait
        } else if matches(["monochrome", "black and white", "grayscale", "sepia"]) {
            self = .monochrome
        } else if matches(["indoor", "room", "house"]) {
            self = .indoor
        } else if matches(["daylight", "outdoor", "sky"]) {
            self = .daylight
        } else {
            self = .unsure
        }
    }
}
