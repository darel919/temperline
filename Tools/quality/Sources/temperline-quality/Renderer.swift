// SPDX-License-Identifier: AGPL-3.0-only

import CoreVideo
import TemperlineRust

struct Renderer {
    private let engine: RustEngine
    private let width: Int
    private let height: Int
    private let tenBit: Bool

    init(_ configuration: RustConfiguration) throws {
        engine = try RustEngine(configuration)
        width = configuration.outputWidth
        height = configuration.outputHeight
        tenBit = configuration.tenBit
    }

    func process(luma: [UInt8], cb: [UInt8], cr: [UInt8], width: Int, height: Int, index: Int) throws -> [CVPixelBuffer] {
        try engine.process(
            luma: luma, cb: cb, cr: cr, width: width, height: height,
            time: RustTime(numerator: Int64(index), denominator: 25),
            framePeriod: RustTime(numerator: 1, denominator: 25), limit: nil)
        return try rendered()
    }

    func process(_ picture: Picture, index: Int) throws -> [CVPixelBuffer] {
        try process(
            luma: picture.luma.samples, cb: picture.cb.samples, cr: picture.cr.samples, width: picture.luma.width,
            height: picture.luma.height, index: index)
    }

    func finish() throws -> [CVPixelBuffer] {
        try engine.finish(limit: nil)
        return try rendered()
    }

    private func rendered() throws -> [CVPixelBuffer] {
        let format = tenBit
            ? kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange : kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange
        return try (0..<engine.frameCount).map { index in
            var buffer: CVPixelBuffer?
            CVPixelBufferCreate(nil, width, height, format, nil, &buffer)
            guard let buffer else { throw ToolError.noPictureBuffer }
            _ = try engine.copyFrame(index, into: buffer)
            return buffer
        }
    }
}
