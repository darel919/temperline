// SPDX-License-Identifier: AGPL-3.0-only

import TemperlineMPEG
import simd

public enum SceneCutDetector {
    public static let defaultThreshold = 0.35

    public static func shots(frames: [VideoFrame], threshold: Double = defaultThreshold) -> [Range<Int>] {
        guard !frames.isEmpty else { return [] }
        var ranges: [Range<Int>] = []
        var start = 0
        var previous = signature(of: frames[0])
        for index in 1..<frames.count {
            let current = signature(of: frames[index])
            if distance(previous, current) > threshold {
                ranges.append(start..<index)
                start = index
            }
            previous = current
        }
        ranges.append(start..<frames.count)
        return ranges
    }

    static func signature(of frame: VideoFrame) -> [Double] {
        var histogram = [Double](repeating: 0, count: 16)
        var chroma = SIMD2<Double>.zero
        var count = 0
        let luma = frame.luma
        var y = 0
        while y < luma.height {
            let rowStart = y * luma.width
            var x = 0
            while x < luma.width {
                let value = luma.samples[rowStart + x]
                histogram[min(Int(value) / 16, 15)] += 1
                let chromaX = min(x / 2, frame.cb.width - 1)
                let chromaY = min(y / 2, frame.cb.height - 1)
                if frame.cb.width > 0, frame.cb.height > 0 {
                    chroma.x += Double(frame.cb.samples[chromaY * frame.cb.width + chromaX]) - 128
                    chroma.y += Double(frame.cr.samples[chromaY * frame.cr.width + chromaX]) - 128
                }
                count += 1
                x += 4
            }
            y += 4
        }
        guard count > 0 else { return Array(repeating: 0, count: 18) }
        let scale = 1 / Double(count)
        let normalized = histogram.map { $0 * scale }
        return normalized + [chroma.x * scale / 128, chroma.y * scale / 128]
    }

    static func distance(_ first: [Double], _ second: [Double]) -> Double {
        guard first.count == second.count, first.count >= 16 else { return 0 }
        var histogram = 0.0
        for index in 0..<16 {
            histogram += abs(first[index] - second[index])
        }
        var chroma = 0.0
        for index in 16..<first.count {
            chroma += abs(first[index] - second[index])
        }
        return 0.7 * histogram / 2 + 0.3 * chroma
    }
}
