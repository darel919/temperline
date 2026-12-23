// SPDX-License-Identifier: AGPL-3.0-only

import TemperlineMPEG

enum Sequence {
    static let width = 720
    static let height = 576
    static let count = 12
    private static let cut = 8

    static func frames() -> [VideoFrame] {
        (0..<count).map { index in
            VideoFrame(
                luma: plane(width, height, index: index, kind: 0),
                cb: plane(width / 2, height / 2, index: index, kind: 1),
                cr: plane(width / 2, height / 2, index: index, kind: 2),
                presentationTime: Rational(Int64(index), 25), topFieldFirst: true)
        }
    }

    private static func plane(_ width: Int, _ height: Int, index: Int, kind: Int) -> Plane {
        var samples = [UInt8](repeating: 0, count: width * height)
        for y in 0..<height {
            let field = 2 * index + (y & 1)
            for x in 0..<width {
                samples[y * width + x] = UInt8(sample(x, y, field: field, index: index, kind: kind))
            }
        }
        return Plane(width: width, height: height, samples: samples)
    }

    private static func sample(_ x: Int, _ y: Int, field: Int, index: Int, kind: Int) -> Int {
        let scale = kind == 0 ? 1 : 2
        let (across, down) = (x * scale, y * scale)
        let scene = index >= cut ? 1 : 0
        let moving = down >= 192 && down < 416
        let drift = moving ? field * 3 : 0
        let square = across >= 80 + field * 7 && across < 176 + field * 7 && down >= 240 && down < 336
        let grain = hash(across / scale + index * 131, down / scale + kind * 977)
        if kind == 0 {
            let texture = noise(across + drift, down + scene * 4096)
            let base = scene == 0 ? 40 + texture * 150 / 255 : 130 + texture * 100 / 255
            return square ? 200 - (across + down) % 24 : base + grain % 3 - 1
        }
        let tone = noise((across + drift) / 3 + kind * 512, down / 3 + scene * 1024)
        let base = 104 + tone * 48 / 255
        return square ? (kind == 1 ? 90 : 170) : base + grain % 9 - 4
    }

    private static func hash(_ x: Int, _ y: Int) -> Int {
        var value = UInt32(truncatingIfNeeded: x &* 374_761_393 &+ y &* 668_265_263)
        value = (value ^ (value >> 13)) &* 1_274_126_177
        return Int((value ^ (value >> 16)) & 255)
    }

    private static func noise(_ x: Int, _ y: Int) -> Int {
        let (column, row) = (x / 5, y / 5)
        let (right, below) = (x % 5, y % 5)
        let top = hash(column, row) * (5 - right) + hash(column + 1, row) * right
        let bottom = hash(column, row + 1) * (5 - right) + hash(column + 1, row + 1) * right
        return (top * (5 - below) + bottom * below) / 25
    }
}
