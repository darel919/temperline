// SPDX-License-Identifier: AGPL-3.0-only

import Metal
import TemperlineAnalysis
import TemperlineMPEG

private struct Upload {
    var planes: PlaneSet
    var commands: (any MTLCommandBuffer)?
}

public final class VideoEngine {
    public let configuration: EngineConfiguration
    private let context: MetalContext
    private let renderer: OutputRenderer
    private let motion: MotionPass
    private let output: PlaneSet
    private let cleanup: ColourCleanup?
    private let detail: DetailRecovery?
    private var window = FieldWindow()
    private var sceneCut = SceneCutGate()
    private var shot = 0
    private var uploads: [Upload] = []
    private var uploadIndex = 0
    private var firstPass = 0
    private var secondPass = 0
    private var lastPlanes: (planes: PlaneSet, time: Rational)?
    private var colourTable: @Sendable (Rational) -> ColourTable = { _ in .identity }

    private var stabilisation: @Sendable (Rational) -> FrameCorrection? = { _ in nil }

    private static let uploadSlots = 4

    public init(context: MetalContext, configuration: EngineConfiguration) throws {
        self.context = context
        self.configuration = configuration
        renderer = try OutputRenderer(context: context, configuration: configuration)
        let workspace = try MotionWorkspace(
            context: context, width: configuration.source.width, height: configuration.source.height)
        motion = MotionPass(context: context, workspace: workspace)
        output = try PlaneSet(
            context: context, width: configuration.source.width, height: configuration.source.height,
            format: .r16Float)
        cleanup = configuration.remaster
            ? try ColourCleanup(context: context, configuration: configuration) : nil
        detail = configuration.recoversDetail
            ? try DetailRecovery(context: context, configuration: configuration) : nil
        uploads = try (0..<Self.uploadSlots).map { _ in
            Upload(planes: try PlaneSet(
                context: context, width: configuration.source.width, height: configuration.source.height,
                format: .r8Unorm, shared: true))
        }
    }

    public func setColour(_ provider: @escaping @Sendable (Rational) -> ColourTable) {
        colourTable = provider
    }

    public func setStabilisation(_ provider: @escaping @Sendable (Rational) -> FrameCorrection?) {
        stabilisation = provider
    }

    public func setNoise(_ level: Float) {
        renderer.noise = level
    }

    public func process(
        _ frame: VideoFrame, framePeriod: Rational, upTo limit: Rational? = nil
    ) throws -> [RenderedFrame] {
        let commands = try makeCommands()
        let upload = try fill(frame, commands: commands)
        var rendered: [RenderedFrame] = []
        if configuration.scan == .progressive {
            rendered.append(try renderDirect(upload, time: frame.presentationTime, commands: commands))
        } else if configuration.draft {
            rendered = try renderDraftFields(
                frame, upload: upload, framePeriod: framePeriod, upTo: limit, commands: commands)
        } else {
            try appendFields(frame, upload: upload, framePeriod: framePeriod, commands: commands)
            rendered = try advance(final: false, upTo: limit, commands: commands)
        }
        commands.commit()
        return rendered
    }

    public func finish(upTo limit: Rational? = nil) throws -> [RenderedFrame] {
        guard configuration.scan != .progressive else { return [] }
        let commands = try makeCommands()
        let rendered = try advance(final: true, upTo: limit, commands: commands)
        commands.commit()
        reset()
        return rendered
    }

    public func reset() {
        window = FieldWindow()
        sceneCut = SceneCutGate()
        (firstPass, secondPass, shot) = (0, 0, 0)
    }

    public func renderOriginal(_ frame: VideoFrame) throws -> RenderedFrame {
        let commands = try makeCommands()
        let upload = try fill(frame, commands: commands)
        let result = try renderDirect(upload, time: frame.presentationTime, commands: commands)
        commands.commit()
        return result
    }

    public func renderLastAgain() throws -> RenderedFrame? {
        guard let last = lastPlanes else { return nil }
        let commands = try makeCommands()
        let result = try renderDirect(last.planes, time: last.time, commands: commands)
        commands.commit()
        return result
    }

    private func makeCommands() throws -> any MTLCommandBuffer {
        guard let commands = context.queue.makeCommandBuffer() else { throw EngineError.renderFailed }
        return commands
    }

    private func fill(_ frame: VideoFrame, commands: any MTLCommandBuffer) throws -> PlaneSet {
        uploadIndex = (uploadIndex + 1) % uploads.count
        uploads[uploadIndex].commands?.waitUntilCompleted()
        uploads[uploadIndex].commands = commands
        let planes = uploads[uploadIndex].planes
        for (texture, plane) in zip(planes.all, [frame.luma, frame.cb, frame.cr]) {
            plane.samples.withUnsafeBytes { bytes in
                guard let base = bytes.baseAddress else { return }
                texture.replace(
                    region: MTLRegionMake2D(0, 0, plane.width, plane.height), mipmapLevel: 0, withBytes: base,
                    bytesPerRow: plane.width)
            }
        }
        return try cleanup?.clean(planes, commands: commands) ?? planes
    }

    private func renderDirect(
        _ planes: PlaneSet, time: Rational, commands: any MTLCommandBuffer
    ) throws -> RenderedFrame {
        guard let encoder = commands.makeComputeCommandEncoder() else { throw EngineError.renderFailed }
        defer { encoder.endEncoding() }
        renderer.setTable(colourTable(time))
        renderer.correction = stabilisation(time)
        let buffer = try renderer.render(planes, on: encoder)
        return RenderedFrame(pixelBuffer: buffer, presentationTime: time, commands: commands)
    }

    private func appendFields(
        _ frame: VideoFrame, upload: PlaneSet, framePeriod: Rational, commands: any MTLCommandBuffer
    ) throws {
        guard let encoder = commands.makeComputeCommandEncoder() else { throw EngineError.renderFailed }
        defer { encoder.endEncoding() }
        for (order, parity) in parities.enumerated() {
            if sceneCut.isCut(frame.luma, parity: parity) { shot += 1 }
            let field = try window.recycled() ?? FieldUnit(
                context: context, width: configuration.source.width, height: configuration.source.height)
            field.parity = parity
            field.shot = shot
            field.time = frame.presentationTime + framePeriod * Rational(Int64(order), 2)
            encodeGuess(upload, parity: parity, into: field.guess, on: encoder)
            motion.buildPyramid(field.guessPyramid, from: field.guess.luma, on: encoder)
            window.append(field)
        }
    }

    private var parities: [Int] {
        configuration.scan == .topFirst ? [0, 1] : [1, 0]
    }

    private func encodeGuess(
        _ upload: PlaneSet, parity: Int, into guess: PlaneSet, on encoder: any MTLComputeCommandEncoder
    ) {
        for (index, (woven, target)) in zip(upload.all, guess.all).enumerated() {
            context.dispatch(
                index == 0 ? "spatialGuessLuma" : "spatialGuessChroma", on: encoder, textures: [woven, target],
                bytes: packed(Int32(parity)), width: target.width, height: target.height)
        }
    }

    private func renderDraftFields(
        _ frame: VideoFrame, upload: PlaneSet, framePeriod: Rational, upTo limit: Rational?,
        commands: any MTLCommandBuffer
    ) throws -> [RenderedFrame] {
        var rendered: [RenderedFrame] = []
        for (order, parity) in parities.enumerated() {
            guard let encoder = commands.makeComputeCommandEncoder() else { throw EngineError.renderFailed }
            encodeGuess(upload, parity: parity, into: output, on: encoder)
            encoder.endEncoding()
            let time = frame.presentationTime + framePeriod * Rational(Int64(order), 2)
            lastPlanes = (output, time)
            rendered.append(try renderDirect(output, time: time, commands: commands))
            if let limit, time >= limit { break }
        }
        return rendered
    }

    private func advance(
        final: Bool, upTo limit: Rational?, commands: any MTLCommandBuffer
    ) throws -> [RenderedFrame] {
        var rendered: [RenderedFrame] = []
        while true {
            if firstPass < window.count, final || firstPass + FieldWindow.reach < window.count {
                try refine(firstPass, commands: commands)
                firstPass += 1
            } else if secondPass < firstPass, final || secondPass + FieldWindow.reach < firstPass {
                rendered.append(try emit(secondPass, commands: commands))
                secondPass += 1
                window.retire(before: secondPass - FieldWindow.reach)
                if let limit, let time = rendered.last?.presentationTime, time >= limit { return rendered }
            } else {
                return rendered
            }
        }
    }

    private func refine(_ index: Int, commands: any MTLCommandBuffer) throws {
        guard let field = window.field(index) else { throw EngineError.renderFailed }
        let target = Reference(planes: field.guess, pyramid: field.guessPyramid, parity: field.parity, distance: 0)
        let references = window.neighbours(of: index).map { other in
            Reference(
                planes: other.field.guess, pyramid: other.field.guessPyramid,
                parity: other.field.parity, distance: other.distance)
        }
        let input = FusionInput(target: target, guess: field.guess, references: references, keep: field.vectors)
        field.seededNeighbours = window.neighbours(of: index).map(\.distance)
        try motion.estimate(input, on: commands)
        guard let encoder = commands.makeComputeCommandEncoder() else { throw EngineError.renderFailed }
        defer { encoder.endEncoding() }
        motion.fuse(input, into: field.refined, on: encoder)
        motion.buildPyramid(field.refinedPyramid, from: field.refined.luma, on: encoder)
    }

    private func emit(_ index: Int, commands: any MTLCommandBuffer) throws -> RenderedFrame {
        guard let field = window.field(index) else { throw EngineError.renderFailed }
        let target = Reference(planes: field.refined, pyramid: field.refinedPyramid, parity: field.parity, distance: 0)
        let references = window.neighbours(of: index).map { other in
            Reference(
                planes: other.field.refined, pyramid: other.field.refinedPyramid,
                parity: other.field.parity, distance: other.distance)
        }
        let seeds = window.neighbours(of: index).compactMap { other in
            field.seededNeighbours.firstIndex(of: other.distance).map { field.vectors[$0] }
        }
        let input = FusionInput(
            target: target, guess: field.guess, references: references,
            seeds: seeds.count == references.count ? seeds : [])
        try motion.estimate(input, on: commands)
        guard let encoder = commands.makeComputeCommandEncoder() else { throw EngineError.renderFailed }
        defer { encoder.endEncoding() }
        motion.fuse(input, into: output, on: encoder)
        let vectors = motion.workspace.finest
        let steadied = cleanup?.steady(output, along: references, vectors: vectors, on: encoder) ?? output
        let planes = detail?.recover(
            steadied, parity: field.parity, along: references, vectors: vectors, on: encoder) ?? steadied
        lastPlanes = (planes, field.time)
        renderer.setTable(colourTable(field.time))
        renderer.correction = stabilisation(field.time)
        let buffer = try renderer.render(planes, on: encoder)
        return RenderedFrame(pixelBuffer: buffer, presentationTime: field.time, commands: commands)
    }
}
