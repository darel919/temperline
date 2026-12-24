// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineRust

public struct ConversionJob: Sendable {
    let gate: PauseGate
    private static let previewInterval: TimeInterval = 0.1

    public init(gate: PauseGate = PauseGate()) {
        self.gate = gate
    }

    public func run(
        _ request: ConversionRequest, progress: @escaping @Sendable (ConversionProgress) -> Void = { _ in }
    ) async throws -> ConversionResult {
        guard let first = request.sources.first,
            request.sources.allSatisfy({ FileManager.default.fileExists(atPath: $0.path) })
        else { throw ConversionError.sourceMissing }
        let control = try RustControl()
        gate.attach(control)
        defer { gate.detach(control) }
        let sources = request.sources
        let recording = try await EngineWork.run(cancelling: control) { try RustRecording(urls: sources) }
        let analysis: ClipAnalysis
        if let known = request.analysis {
            analysis = known
        } else {
            analysis = try await ClipAnalyzer.analyse(first)
        }
        let modified = try? first.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate
        let recordedAt = RecordingDateResolver.resolve(inStream: request.recordedAt, sourceModified: modified)?.date
        try FileManager.default.createDirectory(at: request.outputDirectory, withIntermediateDirectories: true)
        let destination = OutputNaming.uniqueURL(
            for: first, fileExtension: Self.fileExtension, in: request.outputDirectory)
        let temporary = TemporaryFile.url(for: destination)
        do {
            let written = try await EngineWork.run(cancelling: control) {
                try Self.write(
                    recording, analysis: analysis, request: request, to: temporary, recordedAt: recordedAt,
                    control: control, progress: progress)
            }
            try await OutputVerifier.verify(
                temporary, expecting: try Self.expectation(of: written, analysis: analysis, request: request))
            let final = OutputNaming.uniqueURL(
                for: first, fileExtension: Self.fileExtension, in: request.outputDirectory)
            try FileManager.default.moveItem(at: temporary, to: final)
            if let recordedAt {
                try FileManager.default.setAttributes(
                    [.creationDate: recordedAt, .modificationDate: recordedAt], ofItemAtPath: final.path)
            }
            return ConversionResult(
                output: final, frames: written.frames, repairedDamage: written.repairedDamage, audioNote: nil)
        } catch {
            try? FileManager.default.removeItem(at: temporary)
            throw error
        }
    }

    private static let fileExtension = "mp4"

    private static func write(
        _ recording: RustRecording, analysis: ClipAnalysis, request: ConversionRequest, to url: URL,
        recordedAt: Date?, control: RustControl, progress: @Sendable (ConversionProgress) -> Void
    ) throws -> RustConversionResult {
        var pictures = PictureBuffers(isPAL: analysis.info.raster.isPAL)
        var lastPreview = Date.distantPast
        return try RustConverter.convert(
            recording, analysis: analysis.engine, clip: RustClipSettings(request.clip),
            output: RustOutputSettings(request.settings), to: url, recordedAt: recordedAt, control: control
        ) { update in
            var preview: RenderedFrame?
            if Date.now.timeIntervalSince(lastPreview) >= previewInterval {
                preview = try? pictures.frame(from: update)
                lastPreview = .now
            }
            progress(
                ConversionProgress(
                    framesDone: update.framesDone, framesTotal: update.framesTotal, preview: preview))
        }
    }

    private static func expectation(
        of written: RustConversionResult, analysis: ClipAnalysis, request: ConversionRequest
    ) throws -> OutputExpectation {
        OutputExpectation(
            frames: written.frames, duration: Rational(written.duration),
            size: try analysis.outputSize(settings: request.clip, output: request.settings),
            format: request.settings.format, isPAL: analysis.info.raster.isPAL,
            audioChannels: written.audioChannels)
    }
}
