// SPDX-License-Identifier: AGPL-3.0-only

import Metal
import TemperlineMPEG

struct Pyramid {
    static let levels = 4
    let images: [any MTLTexture]

    init(context: MetalContext, width: Int, height: Int) throws {
        images = try (0..<Self.levels).map { level in
            try context.texture(.r16Float, width: width >> level, height: height >> level)
        }
    }
}

final class FieldUnit {
    let guess: PlaneSet
    let guessPyramid: Pyramid
    let refined: PlaneSet
    let refinedPyramid: Pyramid
    let vectors: [any MTLTexture]
    var seededNeighbours: [Int] = []
    var parity = 0
    var index = 0
    var shot = 0
    var time = Rational.zero

    init(context: MetalContext, width: Int, height: Int) throws {
        guess = try PlaneSet(context: context, width: width, height: height, format: .r16Float)
        guessPyramid = try Pyramid(context: context, width: width, height: height)
        refined = try PlaneSet(context: context, width: width, height: height, format: .r16Float)
        refinedPyramid = try Pyramid(context: context, width: width, height: height)
        vectors = try (0..<MotionWorkspace.maximumReferences).map { _ in
            try context.texture(.rgba16Float, width: (width + 7) / 8, height: (height + 7) / 8)
        }
    }
}
