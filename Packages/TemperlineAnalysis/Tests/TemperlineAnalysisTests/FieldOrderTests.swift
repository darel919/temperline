// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineMPEG
import Testing

@testable import TemperlineAnalysis

struct FieldOrderTests {
    @Test func detectsTopFirst() {
        let frames = (0..<10).map { interlacedFrame(index: $0, topFieldFirst: true) }
        let result = FieldOrderDetector.detect(frames: frames, streamTopFieldFirst: nil)
        #expect(result.scan == .topFirst)
        #expect(result.source == .content)
        #expect(result.confidence > 0.5)
    }

    @Test func detectsBottomFirst() {
        let frames = (0..<10).map { interlacedFrame(index: $0, topFieldFirst: false) }
        let result = FieldOrderDetector.detect(frames: frames, streamTopFieldFirst: nil)
        #expect(result.scan == .bottomFirst)
        #expect(result.source == .content)
        #expect(result.confidence > 0.5)
    }

    @Test func correctsAWrongStreamFlag() {
        let frames = (0..<10).map { interlacedFrame(index: $0, topFieldFirst: false) }
        let result = FieldOrderDetector.detect(frames: frames, streamTopFieldFirst: true)
        #expect(result.scan == .bottomFirst)
        #expect(result.source == .content)
    }

    @Test func keepsACorrectStreamFlag() {
        let frames = (0..<10).map { interlacedFrame(index: $0, topFieldFirst: true) }
        let result = FieldOrderDetector.detect(frames: frames, streamTopFieldFirst: true)
        #expect(result.scan == .topFirst)
        #expect(result.source == .stream)
    }

    @Test func detectsProgressiveContent() {
        let frames = (0..<10).map { interlacedFrame(index: $0, topFieldFirst: true, progressive: true) }
        let result = FieldOrderDetector.detect(frames: frames, streamTopFieldFirst: nil)
        #expect(result.scan == .progressive)
        #expect(result.source == .content)
    }

    @Test func staticClipKeepsTheFlag() {
        let frames = (0..<8).map { index in
            interlacedFrame(index: index, topFieldFirst: true, pattern: stillPattern)
        }
        let result = FieldOrderDetector.detect(frames: frames, streamTopFieldFirst: true)
        #expect(result.scan == .topFirst)
        #expect(result.source == .stream)
    }

    @Test func staticClipWithoutFlagIsUnsure() {
        let frames = (0..<8).map { index in
            interlacedFrame(index: index, topFieldFirst: true, pattern: stillPattern)
        }
        let result = FieldOrderDetector.detect(frames: frames, streamTopFieldFirst: nil)
        #expect(result.confidence == 0)
    }

    @Test func nonAdjacentPairsAreIgnored() {
        let frames = [0, 1, 2, 5, 6].map { index in
            VideoFrame(
                luma: Plane(width: 8, height: 8),
                cb: Plane(width: 4, height: 4),
                cr: Plane(width: 4, height: 4),
                presentationTime: Rational(Int64(index), 25),
                topFieldFirst: true
            )
        }
        let pairs = FieldOrderDetector.adjacentPairs(in: frames)
        #expect(pairs.count == 3)
    }

    @Test func emptyInputFallsBackToTheFlag() {
        let result = FieldOrderDetector.detect(frames: [], streamTopFieldFirst: false)
        #expect(result.scan == .bottomFirst)
        #expect(result.source == .stream)
    }

    @Test func emptyInputWithoutFlagDefaultsToTopFirst() {
        let result = FieldOrderDetector.detect(frames: [], streamTopFieldFirst: nil)
        #expect(result.scan == .topFirst)
        #expect(result.confidence == 0)
    }

    @Test func resultRoundTripsThroughCodable() throws {
        let result = FieldOrderResult(scan: .bottomFirst, source: .content, confidence: 0.75)
        let data = try JSONEncoder().encode(result)
        let decoded = try JSONDecoder().decode(FieldOrderResult.self, from: data)
        #expect(decoded == result)
    }
}
