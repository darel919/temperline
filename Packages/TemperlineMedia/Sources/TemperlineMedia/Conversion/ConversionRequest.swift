// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineRust

public struct ConversionRequest: Sendable {
    public var sources: [URL]
    public var outputDirectory: URL
    public var settings: OutputSettings
    public var clip: ClipSettings
    public var analysis: ClipAnalysis?
    public var recordedAt: Date?

    public init(
        sources: [URL], outputDirectory: URL, settings: OutputSettings = OutputSettings(),
        clip: ClipSettings = .default, analysis: ClipAnalysis? = nil, recordedAt: Date? = nil
    ) {
        self.sources = sources
        self.outputDirectory = outputDirectory
        self.settings = settings
        self.clip = clip
        self.analysis = analysis
        self.recordedAt = recordedAt
    }
}

public struct ConversionProgress: Sendable {
    public var framesDone: Int
    public var framesTotal: Int
    public var preview: RenderedFrame?

    public var fraction: Double {
        framesTotal > 0 ? min(Double(framesDone) / Double(framesTotal), 1) : 0
    }
}

public struct ConversionResult: Sendable, Equatable {
    public var output: URL
    public var frames: Int
    public var repairedDamage: Bool
    public var audioNote: String?
}

public enum ConversionError: Error, Equatable {
    case sourceMissing
    case unsupportedFilmCadence
    case mismatchedParts
    case writerFailed(String)
    case verificationFailed(String)
    case insufficientSpace(needed: Int64)
}
