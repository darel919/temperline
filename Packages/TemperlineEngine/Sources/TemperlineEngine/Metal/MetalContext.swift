// SPDX-License-Identifier: AGPL-3.0-only

import Metal

public enum EngineError: Error, Sendable {
    case noDevice
    case missingKernel(String)
    case allocationFailed
    case renderFailed
}

public final class MetalContext: Sendable {
    public let device: any MTLDevice
    let queue: any MTLCommandQueue
    private let pipelines: [String: any MTLComputePipelineState]

    private static let kernels = [
        "spatialGuessLuma", "spatialGuessChroma", "smoothVertical", "downsample", "searchMotion",
        "fuseFields", "combCheck", "applyColour", "resample", "sharpen", "storePlane",
    ]

    public init() throws {
        guard let device = MTLCreateSystemDefaultDevice(), let queue = device.makeCommandQueue() else {
            throw EngineError.noDevice
        }
        self.device = device
        self.queue = queue
        let library = try device.makeDefaultLibrary(bundle: .module)
        var states: [String: any MTLComputePipelineState] = [:]
        for name in Self.kernels {
            guard let function = library.makeFunction(name: name) else { throw EngineError.missingKernel(name) }
            states[name] = try device.makeComputePipelineState(function: function)
        }
        pipelines = states
    }

    func dispatch(
        _ name: String, on encoder: any MTLComputeCommandEncoder, textures: [any MTLTexture],
        bytes: [UInt8] = [], width: Int, height: Int
    ) {
        guard let pipeline = pipelines[name] else { return }
        encoder.setComputePipelineState(pipeline)
        for (index, texture) in textures.enumerated() {
            encoder.setTexture(texture, index: index)
        }
        if !bytes.isEmpty {
            bytes.withUnsafeBytes { buffer in
                guard let base = buffer.baseAddress else { return }
                encoder.setBytes(base, length: buffer.count, index: 0)
            }
        }
        let threadWidth = pipeline.threadExecutionWidth
        let threadHeight = max(pipeline.maxTotalThreadsPerThreadgroup / threadWidth, 1)
        encoder.dispatchThreads(
            MTLSize(width: width, height: height, depth: 1),
            threadsPerThreadgroup: MTLSize(width: threadWidth, height: threadHeight, depth: 1))
    }

    func texture(_ format: MTLPixelFormat, width: Int, height: Int, shared: Bool = false) throws -> any MTLTexture {
        let descriptor = MTLTextureDescriptor.texture2DDescriptor(
            pixelFormat: format, width: width, height: height, mipmapped: false)
        descriptor.usage = [.shaderRead, .shaderWrite]
        descriptor.storageMode = shared ? .shared : .private
        guard let texture = device.makeTexture(descriptor: descriptor) else { throw EngineError.allocationFailed }
        return texture
    }
}

func packed<Value: BitwiseCopyable>(_ value: Value) -> [UInt8] {
    withUnsafeBytes(of: value) { Array($0) }
}
