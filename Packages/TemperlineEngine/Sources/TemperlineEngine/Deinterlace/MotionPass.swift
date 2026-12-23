// SPDX-License-Identifier: AGPL-3.0-only

import Metal

struct SearchParameters: BitwiseCopyable {
    var mode: Int32
    var integerSteps: Int32
    var fractionalSteps: Int32
    var penalty: Float
}

struct FusionParameters {
    var parity: Int32 = 0
    var referenceCount: Int32 = 0
    var planeScale: Float = 1
    var blockSigma: Float = 0.022
    var localSigma: Float = 0.12
    var spatialWeight: Float = 0.006
    var referenceParity: [Int32] = []
    var distanceWeight: [Float] = []
    var referenceDistance: [Int32] = []

    var bytes: [UInt8] {
        var result = packed(parity) + packed(referenceCount) + packed(planeScale)
        result += packed(blockSigma) + packed(localSigma) + packed(spatialWeight)
        for index in 0..<6 { result += packed(index < referenceParity.count ? referenceParity[index] : 0) }
        for index in 0..<6 { result += packed(index < distanceWeight.count ? distanceWeight[index] : 0) }
        for index in 0..<6 { result += packed(index < referenceDistance.count ? referenceDistance[index] : 0) }
        return result
    }
}

struct Reference {
    var planes: PlaneSet
    var pyramid: Pyramid
    var parity: Int
    var distance: Int
}

struct MotionWorkspace {
    static let maximumReferences = 6
    let levels: [[any MTLTexture]]
    let scratch: any MTLTexture

    init(context: MetalContext, width: Int, height: Int) throws {
        levels = try (0..<Self.maximumReferences).map { _ in
            try (0..<Pyramid.levels).map { level in
                try context.texture(
                    .rgba16Float, width: ((width >> level) + 7) / 8, height: ((height >> level) + 7) / 8)
            }
        }
        scratch = try context.texture(.rg16Float, width: width, height: height)
    }

    var finest: [any MTLTexture] { levels.map { $0[0] } }
}

struct FusionInput {
    var target: Reference
    var guess: PlaneSet
    var references: [Reference]
    var seeds: [any MTLTexture] = []
    var keep: [any MTLTexture] = []
}

struct MotionPass {
    let context: MetalContext
    let workspace: MotionWorkspace

    private static let distanceWeights: [Float] = [1.0, 0.7, 0.45]

    static func weight(distance: Int) -> Float {
        distanceWeights[min(abs(distance), distanceWeights.count) - 1]
    }

    func buildPyramid(_ pyramid: Pyramid, from plane: any MTLTexture, on encoder: any MTLComputeCommandEncoder) {
        context.dispatch(
            "smoothVertical", on: encoder, textures: [plane, pyramid.images[0]],
            width: plane.width, height: plane.height)
        for level in 1..<Pyramid.levels {
            let target = pyramid.images[level]
            context.dispatch(
                "downsample", on: encoder, textures: [pyramid.images[level - 1], target],
                width: target.width, height: target.height)
        }
    }

    func estimate(_ input: FusionInput, on commands: any MTLCommandBuffer) throws {
        guard let encoder = commands.makeComputeCommandEncoder(dispatchType: .concurrent) else {
            throw EngineError.renderFailed
        }
        defer { encoder.endEncoding() }
        if input.seeds.count == input.references.count {
            for (slot, reference) in input.references.enumerated() {
                refine(input, reference: reference, slot: slot, on: encoder)
            }
            return
        }
        for level in stride(from: Pyramid.levels - 1, through: 0, by: -1) {
            for (slot, reference) in input.references.enumerated() {
                search(input, reference: reference, slot: slot, level: level, on: encoder)
            }
            encoder.memoryBarrier(scope: .textures)
        }
    }

    func fuse(_ input: FusionInput, into output: PlaneSet, on encoder: any MTLComputeCommandEncoder) {
        var finest = workspace.finest
        for slot in input.keep.indices where slot < input.references.count {
            finest[slot] = input.keep[slot]
        }
        var parameters = FusionParameters(
            parity: Int32(input.target.parity), referenceCount: Int32(input.references.count),
            referenceParity: input.references.map { Int32($0.parity) },
            distanceWeight: input.references.map { Self.weight(distance: $0.distance) },
            referenceDistance: input.references.map { Int32($0.distance) })
        let outputs = output.all
        for (planeIndex, guess) in input.guess.all.enumerated() {
            parameters.planeScale = planeIndex == 0 ? 1 : 2
            fusePlane(input, planeIndex: planeIndex, vectors: finest, parameters: parameters, on: encoder)
            context.dispatch(
                "combCheck", on: encoder, textures: [workspace.scratch, guess, outputs[planeIndex]],
                bytes: packed(Int32(input.target.parity)) + packed(Float(0.15)),
                width: guess.width, height: guess.height)
        }
    }

    private func fusePlane(
        _ input: FusionInput, planeIndex: Int, vectors: [any MTLTexture], parameters: FusionParameters,
        on encoder: any MTLComputeCommandEncoder
    ) {
        let guess = input.guess.all[planeIndex]
        var textures: [any MTLTexture] = [guess, workspace.scratch]
        for slot in 0..<MotionWorkspace.maximumReferences {
            textures.append(slot < input.references.count ? input.references[slot].planes.all[planeIndex] : guess)
        }
        textures += vectors
        context.dispatch(
            "fuseFields", on: encoder, textures: textures, bytes: parameters.bytes,
            width: guess.width, height: guess.height)
    }

    private func refine(
        _ input: FusionInput, reference: Reference, slot: Int, on encoder: any MTLComputeCommandEncoder
    ) {
        let parameters = SearchParameters(mode: 2, integerSteps: 1, fractionalSteps: 2, penalty: 0.0004)
        let vectors = workspace.levels[slot][0]
        context.dispatch(
            "searchMotion", on: encoder,
            textures: [input.target.pyramid.images[0], reference.pyramid.images[0], input.seeds[slot], vectors],
            bytes: packed(parameters), width: vectors.width, height: vectors.height)
    }

    private func search(
        _ input: FusionInput, reference: Reference, slot: Int, level: Int, on encoder: any MTLComputeCommandEncoder
    ) {
        let isCoarsest = level == Pyramid.levels - 1
        let parameters = SearchParameters(
            mode: isCoarsest ? 0 : 1, integerSteps: isCoarsest ? 4 : (level == 0 ? 1 : 2),
            fractionalSteps: level == 0 ? 2 : 0, penalty: 0.0004)
        let kept = level == 0 && slot < input.keep.count ? input.keep[slot] : nil
        let vectors = kept ?? workspace.levels[slot][level]
        let seeds = workspace.levels[slot][isCoarsest ? 0 : level + 1]
        context.dispatch(
            "searchMotion", on: encoder,
            textures: [input.target.pyramid.images[level], reference.pyramid.images[level], seeds, vectors],
            bytes: packed(parameters), width: vectors.width, height: vectors.height)
    }
}
