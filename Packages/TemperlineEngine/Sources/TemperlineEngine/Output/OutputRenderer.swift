// SPDX-License-Identifier: AGPL-3.0-only

import CoreVideo
import Metal
import TemperlineAnalysis
import TemperlineMPEG
import simd

private struct ScaleParameters: BitwiseCopyable {
    var scale: Float
    var offset: Float
    var vertical: Int32
}

private struct StoreParameters: BitwiseCopyable {
    var scale: Float
    var maximum: Float
    var step: Float
}

private struct PixelBufferTextures {
    let buffer: CVPixelBuffer
    let luma: any MTLTexture
    let chroma: any MTLTexture
}

final class OutputRenderer {
    let configuration: EngineConfiguration
    private let context: MetalContext
    private let gradedLuma: any MTLTexture
    private let gradedChroma: any MTLTexture
    private let lumaRows: any MTLTexture
    private let lumaScaled: any MTLTexture
    private let lumaSharp: any MTLTexture
    private let chromaRows: any MTLTexture
    private let chromaScaled: any MTLTexture
    private let table: any MTLTexture
    private var tableValues: [SIMD3<Float>] = []
    private var pool: CVPixelBufferPool?
    private var cache: CVMetalTextureCache?

    var noise: Float = 0.008

    init(context: MetalContext, configuration: EngineConfiguration) throws {
        self.context = context
        self.configuration = configuration
        let source = configuration.source
        let output = configuration.output
        gradedLuma = try context.texture(.r16Float, width: source.width, height: source.height)
        gradedChroma = try context.texture(.rg16Float, width: source.width, height: source.height)
        lumaRows = try context.texture(.r16Float, width: output.width, height: source.height)
        lumaScaled = try context.texture(.r16Float, width: output.width, height: output.height)
        lumaSharp = try context.texture(.r16Float, width: output.width, height: output.height)
        chromaRows = try context.texture(.rg16Float, width: output.width / 2, height: source.height)
        chromaScaled = try context.texture(.rg16Float, width: output.width / 2, height: output.height / 2)
        table = try Self.makeTable(context)
        try makePool()
        setTable(ColourTable.identity)
    }

    private static func makeTable(_ context: MetalContext) throws -> any MTLTexture {
        let descriptor = MTLTextureDescriptor()
        descriptor.textureType = .type3D
        descriptor.pixelFormat = .rgba32Float
        descriptor.width = ColourTable.size
        descriptor.height = ColourTable.size
        descriptor.depth = ColourTable.size
        descriptor.usage = .shaderRead
        descriptor.storageMode = .shared
        guard let texture = context.device.makeTexture(descriptor: descriptor) else {
            throw EngineError.allocationFailed
        }
        return texture
    }

    private func makePool() throws {
        let attributes: [String: Any] = [
            kCVPixelBufferPixelFormatTypeKey as String: configuration.pixelFormat,
            kCVPixelBufferWidthKey as String: configuration.output.width,
            kCVPixelBufferHeightKey as String: configuration.output.height,
            kCVPixelBufferMetalCompatibilityKey as String: true,
            kCVPixelBufferIOSurfacePropertiesKey as String: [String: Any](),
        ]
        CVPixelBufferPoolCreate(nil, nil, attributes as CFDictionary, &pool)
        CVMetalTextureCacheCreate(nil, nil, context.device, nil, &cache)
        if pool == nil || cache == nil { throw EngineError.allocationFailed }
    }

    func setTable(_ colourTable: ColourTable) {
        guard colourTable.values != tableValues else { return }
        tableValues = colourTable.values
        let texels = tableValues.map { SIMD4<Float>($0.x, $0.y, $0.z, 1) }
        let size = ColourTable.size
        texels.withUnsafeBytes { bytes in
            guard let base = bytes.baseAddress else { return }
            table.replace(
                region: MTLRegionMake3D(0, 0, 0, size, size, size), mipmapLevel: 0, slice: 0, withBytes: base,
                bytesPerRow: size * MemoryLayout<SIMD4<Float>>.stride,
                bytesPerImage: size * size * MemoryLayout<SIMD4<Float>>.stride)
        }
    }

    func render(_ planes: PlaneSet, on encoder: any MTLComputeCommandEncoder) throws -> CVPixelBuffer {
        let target = try makeTarget()
        context.dispatch(
            "applyColour", on: encoder, textures: planes.all + [table, gradedLuma, gradedChroma],
            width: gradedLuma.width, height: gradedLuma.height)
        scale(on: encoder)
        var luma = lumaScaled
        if configuration.detail != .off {
            context.dispatch(
                "sharpen", on: encoder, textures: [lumaScaled, lumaSharp],
                bytes: packed(configuration.detail.strength) + packed(noise),
                width: lumaSharp.width, height: lumaSharp.height)
            luma = lumaSharp
        }
        store(luma, into: target.luma, on: encoder)
        store(chromaScaled, into: target.chroma, on: encoder)
        return target.buffer
    }

    private func scale(on encoder: any MTLComputeCommandEncoder) {
        let horizontal = Float(configuration.source.width) / Float(configuration.output.width)
        let vertical = Float(configuration.source.height) / Float(configuration.output.height)
        let passes: [(any MTLTexture, any MTLTexture, ScaleParameters)] = [
            (gradedLuma, lumaRows, ScaleParameters(scale: horizontal, offset: 0, vertical: 0)),
            (lumaRows, lumaScaled, ScaleParameters(scale: vertical, offset: 0, vertical: 1)),
            (gradedChroma, chromaRows, ScaleParameters(scale: horizontal * 2, offset: -0.5 * horizontal, vertical: 0)),
            (chromaRows, chromaScaled, ScaleParameters(scale: vertical * 2, offset: 0, vertical: 1)),
        ]
        for (source, target, parameters) in passes {
            context.dispatch(
                "resample", on: encoder, textures: [source, target], bytes: packed(parameters),
                width: target.width, height: target.height)
        }
    }

    private func store(_ source: any MTLTexture, into target: any MTLTexture, on encoder: any MTLComputeCommandEncoder) {
        let parameters = configuration.tenBit
            ? StoreParameters(scale: 1020, maximum: 1023, step: 64.0 / 65535.0)
            : StoreParameters(scale: 255, maximum: 255, step: 1.0 / 255.0)
        context.dispatch(
            "storePlane", on: encoder, textures: [source, target], bytes: packed(parameters),
            width: target.width, height: target.height)
    }

    private func makeTarget() throws -> PixelBufferTextures {
        var buffer: CVPixelBuffer?
        guard let pool, CVPixelBufferPoolCreatePixelBuffer(nil, pool, &buffer) == kCVReturnSuccess, let buffer else {
            throw EngineError.allocationFailed
        }
        attachColourTags(buffer)
        let luma = try wrap(buffer, plane: 0, format: configuration.tenBit ? .r16Unorm : .r8Unorm)
        let chroma = try wrap(buffer, plane: 1, format: configuration.tenBit ? .rg16Unorm : .rg8Unorm)
        return PixelBufferTextures(buffer: buffer, luma: luma, chroma: chroma)
    }

    private func attachColourTags(_ buffer: CVPixelBuffer) {
        let primaries = configuration.source.isPAL
            ? kCVImageBufferColorPrimaries_EBU_3213 : kCVImageBufferColorPrimaries_SMPTE_C
        let tags = [
            (kCVImageBufferColorPrimariesKey, primaries),
            (kCVImageBufferTransferFunctionKey, kCVImageBufferTransferFunction_ITU_R_709_2),
            (kCVImageBufferYCbCrMatrixKey, kCVImageBufferYCbCrMatrix_ITU_R_601_4),
        ]
        for (key, value) in tags {
            CVBufferSetAttachment(buffer, key, value, .shouldPropagate)
        }
    }

    private func wrap(_ buffer: CVPixelBuffer, plane: Int, format: MTLPixelFormat) throws -> any MTLTexture {
        var wrapped: CVMetalTexture?
        guard let cache else { throw EngineError.allocationFailed }
        CVMetalTextureCacheCreateTextureFromImage(
            nil, cache, buffer, nil, format, CVPixelBufferGetWidthOfPlane(buffer, plane),
            CVPixelBufferGetHeightOfPlane(buffer, plane), plane, &wrapped)
        guard let wrapped, let texture = CVMetalTextureGetTexture(wrapped) else { throw EngineError.allocationFailed }
        return texture
    }
}
