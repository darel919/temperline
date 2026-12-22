// SPDX-License-Identifier: AGPL-3.0-only

import Testing

@testable import TemperlineAnalysis

struct SceneKindTests {
    @Test func labelsMapToSceneKinds() {
        #expect(SceneKind(labels: ["sunset over the sea"]) == .sunset)
        #expect(SceneKind(labels: ["night"]) == .night)
        #expect(SceneKind(labels: ["snow field"]) == .snow)
        #expect(SceneKind(labels: ["forest"]) == .forest)
        #expect(SceneKind(labels: ["neon sign"]) == .neon)
        #expect(SceneKind(labels: ["candle"]) == .candlelight)
        #expect(SceneKind(labels: ["portrait"]) == .portrait)
        #expect(SceneKind(labels: ["black and white"]) == .monochrome)
        #expect(SceneKind(labels: ["nightshot"]) == .nightShot)
    }

    @Test func unknownLabelsAreUnsure() {
        #expect(SceneKind(labels: []) == .unsure)
        #expect(SceneKind(labels: ["something else"]) == .unsure)
    }

    @Test func hintsFromLabelsCarryFaces() {
        let hints = SceneHints.fromLabels(["portrait"], faceCount: 2)
        #expect(hints.sceneKind == .portrait)
        #expect(hints.faceCount == 2)
        #expect(hints.hasPeople)
    }
}
