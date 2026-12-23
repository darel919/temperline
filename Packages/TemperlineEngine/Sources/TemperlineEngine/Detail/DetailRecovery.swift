// SPDX-License-Identifier: AGPL-3.0-only

import Metal

private struct ResidualParameters: BitwiseCopyable {
    var parity: Int32
    var moving: Int32
    var factorX: Float
    var factorY: Float
}

private struct Observation {
    var field: any MTLTexture
    var parity: Int
}

struct DetailRecovery {
    private static let passes = 2
    private static let observationCount = MotionWorkspace.maximumReferences + 1

    private let context: MetalContext
    private let factorX: Float
    private let factorY: Float
    private let rows: any MTLTexture
    private let initial: any MTLTexture
    private let estimates: [any MTLTexture]
    private let residuals: [any MTLTexture]
    private let trusted: [any MTLTexture]
    private let range: any MTLTexture
    private let result: any MTLTexture

    init(context: MetalContext, configuration: EngineConfiguration) throws {
        self.context = context
        let source = configuration.source
        let target = configuration.detailRaster
        factorX = Float(target.width) / Float(source.width)
        factorY = Float(target.height) / Float(source.height)
        rows = try context.texture(.r16Float, width: target.width, height: source.height)
        initial = try context.texture(.r16Float, width: target.width, height: target.height)
        estimates = try (0..<Self.passes).map { _ in
            try context.texture(.r16Float, width: target.width, height: target.height)
        }
        residuals = try (0..<Self.observationCount).map { _ in
            try context.texture(.rg16Float, width: source.width, height: source.height / 2)
        }
        trusted = try (0..<Self.observationCount).map { _ in
            try context.texture(.rg16Float, width: source.width, height: source.height / 2)
        }
        range = try context.texture(.rg16Float, width: target.width, height: target.height)
        result = try context.texture(.r16Float, width: target.width, height: target.height)
    }

    func recover(
        _ planes: PlaneSet, parity: Int, along references: [Reference], vectors: [any MTLTexture],
        on encoder: any MTLComputeCommandEncoder
    ) -> PlaneSet {
        context.resample(planes.luma, into: initial, through: rows, on: encoder)
        let observations = [Observation(field: planes.luma, parity: parity)]
            + references.map { Observation(field: $0.planes.luma, parity: $0.parity) }
        var estimate = initial
        for target in estimates {
            compare(estimate, with: observations, vectors: vectors, on: encoder)
            correct(estimate, into: target, observations: observations, vectors: vectors, on: encoder)
            estimate = target
        }
        context.dispatch(
            "detailRange", on: encoder, textures: [initial, range], width: range.width, height: range.height)
        context.dispatch(
            "detailLimit", on: encoder, textures: [estimate, range, result],
            width: result.width, height: result.height)
        var recovered = planes
        recovered.luma = result
        return recovered
    }

    private func compare(
        _ estimate: any MTLTexture, with observations: [Observation], vectors: [any MTLTexture],
        on encoder: any MTLComputeCommandEncoder
    ) {
        for (index, (observation, residual)) in zip(observations, residuals).enumerated() {
            let parameters = ResidualParameters(
                parity: Int32(observation.parity), moving: index > 0 ? 1 : 0, factorX: factorX, factorY: factorY)
            context.dispatch(
                "detailResidual", on: encoder,
                textures: [estimate, observation.field, vectors[max(index - 1, 0)], residual],
                bytes: packed(parameters), width: residual.width, height: residual.height)
            if index > 0 {
                context.dispatch(
                    "detailTrust", on: encoder, textures: [residual, trusted[index]],
                    width: residual.width, height: residual.height)
            }
        }
    }

    private func correct(
        _ estimate: any MTLTexture, into target: any MTLTexture, observations: [Observation],
        vectors: [any MTLTexture], on encoder: any MTLComputeCommandEncoder
    ) {
        var bytes = packed(Int32(observations.count))
        for index in 0..<Self.observationCount {
            bytes += packed(Int32(index < observations.count ? observations[index].parity : 0))
        }
        bytes += packed(factorX) + packed(factorY)
        context.dispatch(
            "detailCorrect", on: encoder, textures: [estimate, target] + [residuals[0]] + trusted.dropFirst() + vectors, bytes: bytes,
            width: target.width, height: target.height)
    }
}
