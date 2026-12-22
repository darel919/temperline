// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineMPEG

struct SplitMix64: RandomNumberGenerator {
    var state: UInt64

    init(seed: UInt64) {
        state = seed
    }

    mutating func next() -> UInt64 {
        state &+= 0x9E37_79B9_7F4A_7C15
        var value = state
        value = (value ^ (value >> 30)) &* 0xBF58_476D_1CE4_E5B9
        value = (value ^ (value >> 27)) &* 0x94D0_49BB_1331_11EB
        return value ^ (value >> 31)
    }
}

func makePlane(width: Int, height: Int, sample: (Int, Int) -> UInt8) -> Plane {
    var samples = [UInt8](repeating: 0, count: width * height)
    for y in 0..<height {
        for x in 0..<width {
            samples[y * width + x] = sample(x, y)
        }
    }
    return Plane(width: width, height: height, samples: samples)
}

func makeFrame(
    luma: Plane,
    cb: UInt8 = 128,
    cr: UInt8 = 128,
    time: Int = 0,
    topFieldFirst: Bool = true
) -> VideoFrame {
    VideoFrame(
        luma: luma,
        cb: Plane(width: max(luma.width / 2, 1), height: max(luma.height / 2, 1), fill: cb),
        cr: Plane(width: max(luma.width / 2, 1), height: max(luma.height / 2, 1), fill: cr),
        presentationTime: Rational(Int64(time), 25),
        topFieldFirst: topFieldFirst
    )
}

func uniformFrame(
    luma: UInt8,
    cb: UInt8 = 128,
    cr: UInt8 = 128,
    width: Int = 64,
    height: Int = 48,
    time: Int = 0
) -> VideoFrame {
    let plane = Plane(width: width, height: height, fill: luma)
    return makeFrame(luma: plane, cb: cb, cr: cr, time: time)
}

func borderedFrame(luma: UInt8, border: Int, width: Int = 64, height: Int = 48) -> VideoFrame {
    let plane = makePlane(width: width, height: height) { x, y in
        let inside = x >= border && x < width - border && y >= border && y < height - border
        return inside ? luma : 0
    }
    return makeFrame(luma: plane)
}

func movingPattern(_ x: Int, _ y: Int, _ time: Double) -> UInt8 {
    let value = 128 + 100 * sin(Double(x) * 0.18 + Double(y) * 0.31 + time * 60)
    return UInt8(clamping: Int(value.rounded()))
}

func stillPattern(_ x: Int, _ y: Int, _ time: Double) -> UInt8 {
    let value = 128 + 100 * sin(Double(x) * 0.2 + Double(y) * 0.3)
    return UInt8(clamping: Int(value.rounded()))
}

func interlacedFrame(
    index: Int,
    topFieldFirst: Bool,
    progressive: Bool = false,
    width: Int = 64,
    height: Int = 48,
    pattern: (Int, Int, Double) -> UInt8 = movingPattern
) -> VideoFrame {
    let time = Double(index) / 25
    let half = 0.5 / 25
    let luma = makePlane(width: width, height: height) { x, y in
        let isTop = y % 2 == 0
        if progressive {
            return pattern(x, y, time)
        }
        if topFieldFirst {
            return pattern(x, y, isTop ? time : time + half)
        }
        return pattern(x, y, isTop ? time + half : time)
    }
    let chroma = Plane(width: width / 2, height: height / 2, fill: 128)
    return VideoFrame(
        luma: luma,
        cb: chroma,
        cr: chroma,
        presentationTime: Rational(Int64(index), 25),
        topFieldFirst: topFieldFirst
    )
}
