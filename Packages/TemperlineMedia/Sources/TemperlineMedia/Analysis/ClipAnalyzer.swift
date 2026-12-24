// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineRust

public struct ClipAnalysis: Sendable, Equatable, Codable {
    public let info: ClipInfo
    public let fieldOrderConfidence: Double
    public let engine: RustAnalysis

    init(_ engine: RustAnalysis) throws {
        let found = try engine.info()
        info = ClipInfo(found.clip)
        fieldOrderConfidence = found.fieldOrderConfidence
        self.engine = engine
    }

    public var reason: ShotReason {
        ShotReason(rawValue: engine.reason)
    }

    public func changes(at seconds: Double, amount: Double) -> [ColourChange] {
        engine.changes(at: seconds, amount: amount).map(ColourChange.init)
    }

    public func outputSize(for size: SizeSetting) -> Raster? {
        try? outputSize(settings: .default, output: OutputSettings(size: size))
    }

    func outputSize(settings: ClipSettings, output: OutputSettings) throws -> Raster {
        let size = try engine.outputSize(clip: RustClipSettings(settings), output: RustOutputSettings(output))
        return Raster(width: size.width, height: size.height)
    }

    public init(from decoder: any Decoder) throws {
        let encoded = try decoder.singleValueContainer().decode(Data.self)
        try self.init(RustAnalysis(encoded: encoded))
    }

    public func encode(to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        try container.encode(engine.encoded())
    }

    public static func == (lhs: ClipAnalysis, rhs: ClipAnalysis) -> Bool {
        lhs.engine === rhs.engine || lhs.engine.encoded() == rhs.engine.encoded()
    }
}

public enum ClipAnalyzer {
    public static func analyse(_ url: URL) async throws -> ClipAnalysis {
        let control = try RustControl()
        return try await EngineWork.run(cancelling: control) {
            let recording = try RustRecording(urls: [url])
            let analysis = try RustAnalysis.analyse(recording, control: control, hints: SceneRecognizer.hints)
            return try ClipAnalysis(analysis)
        }
    }
}
