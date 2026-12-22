// SPDX-License-Identifier: AGPL-3.0-only

import TemperlineMPEG

enum Footage {
    static let framePeriod = Rational(1, 25)
    static let pal = Raster(width: 720, height: 576)

    static func frames(_ raster: Raster, count: Int, panning: Int) -> [VideoFrame] {
        (0..<count).map { index in
            let shift = panning * index
            return VideoFrame(
                luma: plane(raster.width, raster.height) { x, y in lumaCode(x + shift, y) },
                cb: plane(raster.width / 2, raster.height / 2) { x, y in cbCode(x + shift / 2, y) },
                cr: plane(raster.width / 2, raster.height / 2) { x, y in crCode(x + shift / 2, y) },
                presentationTime: Rational(Int64(index), 25),
                topFieldFirst: true)
        }
    }

    private static func plane(_ width: Int, _ height: Int, _ sample: (Int, Int) -> UInt8) -> Plane {
        Plane(
            width: width, height: height,
            samples: (0..<height).flatMap { y in (0..<width).map { x in sample(x, y) } })
    }

    private static func lumaCode(_ x: Int, _ y: Int) -> UInt8 {
        UInt8(y.isMultiple(of: 2) ? 32 + x % 96 : 200 - x % 96)
    }

    private static func cbCode(_ x: Int, _ y: Int) -> UInt8 {
        UInt8(116 + (x / 4) % 24)
    }

    private static func crCode(_ x: Int, _ y: Int) -> UInt8 {
        UInt8(116 + (y / 4) % 24)
    }
}
