// SPDX-License-Identifier: AGPL-3.0-only

import CoreVideo

struct OutputBuffers {
    private let pool: CVPixelBufferPool
    private let isPAL: Bool

    init(configuration: EngineConfiguration) throws {
        let attributes: [String: Any] = [
            kCVPixelBufferPixelFormatTypeKey as String: configuration.pixelFormat,
            kCVPixelBufferWidthKey as String: configuration.output.width,
            kCVPixelBufferHeightKey as String: configuration.output.height,
            kCVPixelBufferMetalCompatibilityKey as String: true,
            kCVPixelBufferIOSurfacePropertiesKey as String: [String: Any](),
        ]
        var created: CVPixelBufferPool?
        CVPixelBufferPoolCreate(nil, nil, attributes as CFDictionary, &created)
        guard let created else { throw EngineError.allocationFailed }
        pool = created
        isPAL = configuration.source.isPAL
    }

    func make() throws -> CVPixelBuffer {
        var buffer: CVPixelBuffer?
        guard CVPixelBufferPoolCreatePixelBuffer(nil, pool, &buffer) == kCVReturnSuccess, let buffer else {
            throw EngineError.allocationFailed
        }
        attachColourTags(buffer)
        return buffer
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
