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

private struct GradedTextures {
    let luma: any MTLTexture
    let chroma: any MTLTexture
    let lumaRows: any MTLTexture
    let chromaRows: any MTLTexture
}

extension MetalContext {
    func resample(
        _ source: any MTLTexture, into target: any MTLTexture, through rows: any MTLTexture,
        on encoder: any MTLComputeCommandEncoder
    ) {
        let horizontal = ScaleParameters(scale: Float(source.width) / Float(target.width), offset: 0, vertical: 0)
        let vertical = ScaleParameters(scale: Float(source.height) / Float(target.height), offset: 0, vertical: 1)
        dispatch(
            "resample", on: encoder, textures: [source, rows], bytes: packed(horizontal),
            width: rows.width, height: rows.height)
        dispatch(
            "resample", on: encoder, textures: [rows, target], bytes: packed(vertical),
            width: target.width, height: target.height)
    }
}

private struct WarpParameters: BitwiseCopyable {
    var columnX: SIMD2<Float>
    var columnY: SIMD2<Float>
    var offset: SIMD2<Float>
    var chroma: Int32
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
    private var graded: GradedTextures?
    private let lumaScaled: any MTLTexture
    private let lumaSharp: any MTLTexture
    private let chromaScaled: any MTLTexture
    private let table: any MTLTexture
    private var tableValues: [SIMD3<Float>] = []
    private var pool: CVPixelBufferPool?
    private var cache: CVMetalTextureCache?

    var noise: Float = 0.008
    var correction: FrameCorrection?

    init(context: MetalContext, configuration: EngineConfiguration) throws {
        self.context = context
        self.configuration = configuration
        let output = configuration.output
        lumaScaled = try context.texture(.r16Float, width: output.width, height: output.height)
        lumaSharp = try context.texture(.r16Float, width: output.width, height: output.height)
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

    private func gradedTextures(width: Int, height: Int) throws -> GradedTextures {
        if let graded, graded.luma.width == width, graded.luma.height == height { return graded }
        let output = configuration.output
        let textures = GradedTextures(
            luma: try context.texture(.r16Float, width: width, height: height),
            chroma: try context.texture(.rg16Float, width: width, height: height),
            lumaRows: try context.texture(.r16Float, width: output.width, height: height),
            chromaRows: try context.texture(.rg16Float, width: output.width / 2, height: height))
        graded = textures
        return textures
    }

    func render(_ planes: PlaneSet, on encoder: any MTLComputeCommandEncoder) throws -> CVPixelBuffer {
        let target = try makeTarget()
        let graded = try gradedTextures(width: planes.luma.width, height: planes.luma.height)
        context.dispatch(
            "applyColour", on: encoder, textures: planes.all + [table, graded.luma, graded.chroma],
            width: graded.luma.width, height: graded.luma.height)
        if let correction {
            warp(correction, from: graded, on: encoder)
        } else {
            scale(graded, on: encoder)
        }
        var luma = lumaScaled
        if configuration.detail != .off {
            context.dispatch(
                "sharpen", on: encoder, textures: [lumaScaled, lumaSharp],
                bytes: packed(configuration.sharpening) + packed(noise),
                width: lumaSharp.width, height: lumaSharp.height)
            luma = lumaSharp
        }
        store(luma, into: target.luma, on: encoder)
        store(chromaScaled, into: target.chroma, on: encoder)
        return target.buffer
    }

    private func scale(_ graded: GradedTextures, on encoder: any MTLComputeCommandEncoder) {
        context.resample(graded.luma, into: lumaScaled, through: graded.lumaRows, on: encoder)
        let horizontal = Float(graded.luma.width) / Float(configuration.output.width)
        let vertical = Float(graded.luma.height) / Float(configuration.output.height)
        let passes: [(any MTLTexture, any MTLTexture, ScaleParameters)] = [
            (graded.chroma, graded.chromaRows,
             ScaleParameters(scale: horizontal * 2, offset: -0.5 * horizontal, vertical: 0)),
            (graded.chromaRows, chromaScaled, ScaleParameters(scale: vertical * 2, offset: 0, vertical: 1)),
        ]
        for (source, target, parameters) in passes {
            context.dispatch(
                "resample", on: encoder, textures: [source, target], bytes: packed(parameters),
                width: target.width, height: target.height)
        }
    }

    private func warp(
        _ correction: FrameCorrection, from graded: GradedTextures, on encoder: any MTLComputeCommandEncoder
    ) {
        let output = SIMD2(Float(configuration.output.width), Float(configuration.output.height))
        let ratio = SIMD2(Float(graded.luma.width), Float(graded.luma.height)) / output
        let cosine = cos(correction.angle)
        let sine = sin(correction.angle)
        let rotateX = SIMD2(cosine, -sine)
        let rotateY = SIMD2(sine, cosine)
        let centre = output / 2
        let origin = centre / correction.zoom + SIMD2(correction.x, correction.y) * output
        let offset = (centre - (rotateX * origin.x + rotateY * origin.y)) * ratio
        for (source, target, chroma) in [(graded.luma, lumaScaled, Int32(0)), (graded.chroma, chromaScaled, Int32(1))] {
            let parameters = WarpParameters(
                columnX: rotateX * ratio / correction.zoom, columnY: rotateY * ratio / correction.zoom,
                offset: offset, chroma: chroma)
            context.dispatch(
                "warp", on: encoder, textures: [source, target], bytes: packed(parameters),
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
