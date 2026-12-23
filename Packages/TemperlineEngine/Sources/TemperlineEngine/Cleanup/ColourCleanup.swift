// SPDX-License-Identifier: AGPL-3.0-only

import Metal
import TemperlineMPEG

struct ColourCleanup {
    private let context: MetalContext
    private let fieldStep: Int32
    private let cb: any MTLTexture
    private let cr: any MTLTexture
    private let steadyCb: any MTLTexture
    private let steadyCr: any MTLTexture

    init(context: MetalContext, configuration: EngineConfiguration) throws {
        self.context = context
        fieldStep = configuration.scan == .progressive ? 1 : 2
        let width = configuration.source.width / 2
        let height = configuration.source.height / 2
        cb = try context.texture(.r16Float, width: width, height: height)
        cr = try context.texture(.r16Float, width: width, height: height)
        steadyCb = try context.texture(.r16Float, width: width, height: height)
        steadyCr = try context.texture(.r16Float, width: width, height: height)
    }

    func clean(_ planes: PlaneSet, commands: any MTLCommandBuffer) throws -> PlaneSet {
        guard let encoder = commands.makeComputeCommandEncoder() else { throw EngineError.renderFailed }
        defer { encoder.endEncoding() }
        context.dispatch(
            "calmColour", on: encoder, textures: [planes.luma, planes.cb, planes.cr, cb, cr],
            bytes: packed(fieldStep), width: cb.width, height: cb.height)
        var calmed = planes
        calmed.cb = cb
        calmed.cr = cr
        return calmed
    }

    func steady(
        _ planes: PlaneSet, along references: [Reference], vectors: [any MTLTexture],
        on encoder: any MTLComputeCommandEncoder
    ) -> PlaneSet {
        let count = min(references.count, MotionWorkspace.maximumReferences)
        guard count > 0 else { return planes }
        var textures: [any MTLTexture] = [planes.luma, planes.cb, planes.cr, steadyCb, steadyCr]
        for plane in 0..<3 {
            for slot in 0..<MotionWorkspace.maximumReferences {
                textures.append(slot < count ? references[slot].planes.all[plane] : planes.all[plane])
            }
        }
        textures += vectors
        context.dispatch(
            "steadyColour", on: encoder, textures: textures, bytes: parameters(references.prefix(count)),
            width: steadyCb.width, height: steadyCb.height)
        var steadied = planes
        steadied.cb = steadyCb
        steadied.cr = steadyCr
        return steadied
    }

    private func parameters(_ references: ArraySlice<Reference>) -> [UInt8] {
        let parities = references.map { Int32($0.parity) }
        let weights = references.map { MotionPass.weight(distance: $0.distance) }
        var bytes = packed(Int32(references.count))
        for slot in 0..<MotionWorkspace.maximumReferences {
            bytes += packed(slot < parities.count ? parities[slot] : 0)
        }
        for slot in 0..<MotionWorkspace.maximumReferences {
            bytes += packed(slot < weights.count ? weights[slot] : 0)
        }
        return bytes
    }
}
