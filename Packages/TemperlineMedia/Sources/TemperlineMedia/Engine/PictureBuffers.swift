// SPDX-License-Identifier: AGPL-3.0-only

import CoreVideo
import TemperlineRust

enum PictureBufferError: Error {
    case allocation
    case layout
}

struct PictureBuffers {
    private struct Shape: Hashable {
        var width: Int
        var height: Int
        var tenBit: Bool
    }

    private let isPAL: Bool
    private var pools: [Shape: CVPixelBufferPool] = [:]

    init(isPAL: Bool) {
        self.isPAL = isPAL
    }

    mutating func make(width: Int, height: Int, tenBit: Bool) throws -> CVPixelBuffer {
        let pool = try pool(for: Shape(width: width, height: height, tenBit: tenBit))
        var buffer: CVPixelBuffer?
        guard CVPixelBufferPoolCreatePixelBuffer(nil, pool, &buffer) == kCVReturnSuccess, let buffer else {
            throw PictureBufferError.allocation
        }
        attachColourTags(buffer)
        return buffer
    }

    mutating func frame(from progress: RustProgress) throws -> RenderedFrame {
        let buffer = try make(width: progress.width, height: progress.height, tenBit: progress.tenBit)
        let row = progress.width * (progress.tenBit ? 2 : 1)
        try fill(buffer, plane: 0, from: progress.luma, row: row, rows: progress.height)
        try fill(buffer, plane: 1, from: progress.chroma, row: row, rows: progress.height / 2)
        return RenderedFrame(pixelBuffer: buffer, presentationTime: Rational(progress.time))
    }

    private mutating func pool(for shape: Shape) throws -> CVPixelBufferPool {
        if let pool = pools[shape] { return pool }
        let format = shape.tenBit
            ? kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange : kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange
        let attributes: [String: Any] = [
            kCVPixelBufferPixelFormatTypeKey as String: format,
            kCVPixelBufferWidthKey as String: shape.width,
            kCVPixelBufferHeightKey as String: shape.height,
            kCVPixelBufferMetalCompatibilityKey as String: true,
            kCVPixelBufferIOSurfacePropertiesKey as String: [String: Any](),
        ]
        var created: CVPixelBufferPool?
        CVPixelBufferPoolCreate(nil, nil, attributes as CFDictionary, &created)
        guard let created else { throw PictureBufferError.allocation }
        pools[shape] = created
        return created
    }

    private func fill(
        _ buffer: CVPixelBuffer, plane: Int, from source: UnsafeBufferPointer<UInt8>, row: Int, rows: Int
    ) throws {
        guard source.count == row * rows, let from = source.baseAddress,
            CVPixelBufferLockBaseAddress(buffer, []) == kCVReturnSuccess
        else { throw PictureBufferError.layout }
        defer { CVPixelBufferUnlockBaseAddress(buffer, []) }
        let stride = CVPixelBufferGetBytesPerRowOfPlane(buffer, plane)
        guard stride >= row, CVPixelBufferGetHeightOfPlane(buffer, plane) >= rows,
            let target = CVPixelBufferGetBaseAddressOfPlane(buffer, plane)
        else { throw PictureBufferError.layout }
        for line in 0..<rows {
            (target + line * stride).copyMemory(from: from + line * row, byteCount: row)
        }
    }

    private func attachColourTags(_ buffer: CVPixelBuffer) {
        let primaries = isPAL ? kCVImageBufferColorPrimaries_EBU_3213 : kCVImageBufferColorPrimaries_SMPTE_C
        let tags = [
            (kCVImageBufferColorPrimariesKey, primaries),
            (kCVImageBufferTransferFunctionKey, kCVImageBufferTransferFunction_ITU_R_709_2),
            (kCVImageBufferYCbCrMatrixKey, kCVImageBufferYCbCrMatrix_ITU_R_601_4),
        ]
        for (key, value) in tags {
            CVBufferSetAttachment(buffer, key, value, .shouldPropagate)
        }
    }
}
