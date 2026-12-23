// SPDX-License-Identifier: AGPL-3.0-only

import TemperlineAnalysis
import TemperlineMPEG
import TemperlineRust

public final class VideoEngine {
    public let configuration: EngineConfiguration
    private let engine: RustEngine
    private let buffers: OutputBuffers

    public init(context: MetalContext, configuration: EngineConfiguration) throws {
        self.configuration = configuration
        buffers = try OutputBuffers(configuration: configuration)
        engine = try Self.translated { try RustEngine(RustConfiguration(configuration)) }
    }

    public func setColour(_ provider: @escaping @Sendable (Rational) -> ColourTable) {
        do {
            try engine.setColour { provider(Rational($0.numerator, $0.denominator)).values }
        } catch {
            assertionFailure("the engine rejected the colour provider")
        }
    }

    public func setStabilisation(_ provider: @escaping @Sendable (Rational) -> FrameCorrection?) {
        do {
            try engine.setStabilisation { time in
                provider(Rational(time.numerator, time.denominator)).map {
                    RustCorrection(x: $0.x, y: $0.y, angle: $0.angle, zoom: $0.zoom)
                }
            }
        } catch {
            assertionFailure("the engine rejected the stabilisation provider")
        }
    }

    public func setNoise(_ level: Float) {
        do {
            try engine.setNoise(level)
        } catch {
            assertionFailure("the engine rejected the noise level")
        }
    }

    public func process(
        _ frame: VideoFrame, framePeriod: Rational, upTo limit: Rational? = nil
    ) throws -> [RenderedFrame] {
        try Self.translated {
            try engine.process(
                luma: frame.luma.samples, cb: frame.cb.samples, cr: frame.cr.samples, width: frame.luma.width,
                height: frame.luma.height, time: RustTime(frame.presentationTime),
                framePeriod: RustTime(framePeriod), limit: limit.map(RustTime.init))
        }
        return try rendered()
    }

    public func finish(upTo limit: Rational? = nil) throws -> [RenderedFrame] {
        try Self.translated { try engine.finish(limit: limit.map(RustTime.init)) }
        return try rendered()
    }

    public func reset() {
        do {
            try engine.reset()
        } catch {
            assertionFailure("the engine could not reset")
        }
    }

    public func renderOriginal(_ frame: VideoFrame) throws -> RenderedFrame {
        try Self.translated {
            try engine.renderOriginal(
                luma: frame.luma.samples, cb: frame.cb.samples, cr: frame.cr.samples, width: frame.luma.width,
                height: frame.luma.height, time: RustTime(frame.presentationTime))
        }
        guard let result = try rendered().first else { throw EngineError.renderFailed }
        return result
    }

    public func renderLastAgain() throws -> RenderedFrame? {
        try Self.translated { try engine.renderLastAgain() }
        return try rendered().first
    }

    private func rendered() throws -> [RenderedFrame] {
        try (0..<engine.frameCount).map { index in
            let buffer = try buffers.make()
            let time = try Self.translated { try engine.copyFrame(index, into: buffer) }
            return RenderedFrame(pixelBuffer: buffer, presentationTime: Rational(time.numerator, time.denominator))
        }
    }

    private static func translated<Value>(_ work: () throws -> Value) throws -> Value {
        do {
            return try work()
        } catch let failure as RustFailure {
            throw failure.kind == .allocationFailed ? EngineError.allocationFailed : EngineError.renderFailed
        }
    }
}

private extension RustTime {
    init(_ time: Rational) {
        self.init(numerator: time.numerator, denominator: time.denominator)
    }
}

private extension RustConfiguration {
    init(_ configuration: EngineConfiguration) {
        let scan: Scan = switch configuration.scan {
        case .topFirst: .topFirst
        case .bottomFirst: .bottomFirst
        case .progressive: .progressive
        }
        let detail: Detail = switch configuration.detail {
        case .off: .off
        case .natural: .natural
        case .crisp: .crisp
        }
        self.init(
            sourceWidth: configuration.source.width, sourceHeight: configuration.source.height,
            outputWidth: configuration.output.width, outputHeight: configuration.output.height, scan: scan,
            detail: detail, tenBit: configuration.tenBit, draft: configuration.draft,
            remaster: configuration.remaster)
    }
}
