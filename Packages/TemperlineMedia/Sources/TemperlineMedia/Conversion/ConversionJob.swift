// SPDX-License-Identifier: AGPL-3.0-only

import AVFoundation
import Foundation
import TemperlineAnalysis
import TemperlineEngine
import TemperlineMPEG

public struct ConversionJob: Sendable {
    private let context: MetalContext
    let gate: PauseGate
    private static let framesInFlight = 3
    private static let previewInterval: TimeInterval = 0.1
    private static let trimMargin = Rational(1, 2)

    public init(context: MetalContext, gate: PauseGate = PauseGate()) {
        self.context = context
        self.gate = gate
    }

    public func run(
        _ request: ConversionRequest, progress: @Sendable (ConversionProgress) -> Void = { _ in }
    ) async throws -> ConversionResult {
        let plan = try await prepare(request)
        try FileManager.default.createDirectory(at: request.outputDirectory, withIntermediateDirectories: true)
        let destination = OutputNaming.uniqueURL(
            for: request.sources[0], fileExtension: plan.fileExtension, in: request.outputDirectory)
        let temporary = TemporaryFile.url(for: destination)
        do {
            let outcome = try await write(plan, to: temporary, progress: progress)
            try await OutputVerifier.verify(temporary, expecting: outcome.expectation)
            let final = OutputNaming.uniqueURL(
                for: request.sources[0], fileExtension: plan.fileExtension, in: request.outputDirectory)
            try FileManager.default.moveItem(at: temporary, to: final)
            if let date = plan.recordedAt {
                try FileManager.default.setAttributes(
                    [.creationDate: date, .modificationDate: date], ofItemAtPath: final.path)
            }
            return ConversionResult(
                output: final, frames: outcome.expectation.frames, repairedDamage: outcome.damaged, audioNote: nil)
        } catch {
            try? FileManager.default.removeItem(at: temporary)
            throw error
        }
    }

    private func write(
        _ plan: ConversionPlan, to url: URL, progress: @Sendable (ConversionProgress) -> Void
    ) async throws -> ConversionOutcome {
        let engine = try VideoEngine(context: context, configuration: plan.configuration)
        let source = plan.colour
        engine.setColour { source.table(at: $0) }
        let stabilisation = plan.stabilisation
        engine.setStabilisation { stabilisation.correction(at: $0.seconds) }
        engine.setNoise(plan.noise)
        let writer = try MovieWriter(
            url: url, fileType: plan.fileType, configuration: plan.configuration, format: plan.format,
            audio: plan.files[0].info.audio, recordedAt: plan.recordedAt)
        do {
            return try await pump(plan, engine: engine, writer: writer, progress: progress)
        } catch {
            writer.cancel()
            throw error
        }
    }

    private func pump(
        _ plan: ConversionPlan, engine: VideoEngine, writer: MovieWriter,
        progress: @Sendable (ConversionProgress) -> Void
    ) async throws -> ConversionOutcome {
        var video = VideoSequence(files: plan.files)
        var audio = AudioSequence(files: plan.files)
        var pending: [RenderedFrame] = []
        var outcome = ConversionOutcome(plan: plan)
        var lastPreview = Date.distantPast
        var draining = false
        while true {
            try Task.checkCancellation()
            await gate.checkpoint()
            try Task.checkCancellation()
            while !draining && pending.count < Self.framesInFlight {
                try Task.checkCancellation()
                let rendered: [RenderedFrame]
                if let frame = try video.next(), !plan.window.isPast(frame.presentationTime, by: Self.trimMargin) {
                    if plan.window.isBefore(frame.presentationTime, by: Self.trimMargin) { continue }
                    if plan.window.contains(frame.presentationTime) {
                        if frame.repeatFirstField { throw ConversionError.unsupportedFilmCadence }
                        outcome.damaged = outcome.damaged || frame.isDamaged
                    }
                    rendered = try engine.process(frame, framePeriod: plan.framePeriod)
                } else {
                    rendered = try engine.finish()
                    draining = true
                }
                pending += rendered.filter { plan.window.contains($0.presentationTime) }
            }
            guard !pending.isEmpty else { break }
            let frame = pending.removeFirst()
            try frame.wait()
            try feedAudio(
                &audio, writer: writer, from: plan.window.start, upTo: frame.presentationTime + Rational(1),
                outcome: &outcome)
            while !writer.wantsVideo {
                try feedAudio(&audio, writer: writer, from: plan.window.start, upTo: outcome.audioLimit,
                    outcome: &outcome)
                try await Task.sleep(for: .milliseconds(2))
            }
            try writer.append(frame, at: frame.presentationTime - plan.window.start)
            outcome.record(frame)
            var preview: RenderedFrame?
            if Date.now.timeIntervalSince(lastPreview) >= Self.previewInterval {
                preview = frame
                lastPreview = .now
            }
            progress(ConversionProgress(framesDone: outcome.written, framesTotal: plan.expectedFrames, preview: preview))
        }
        writer.finishVideo()
        while !outcome.audioFinished {
            try Task.checkCancellation()
            try feedAudio(&audio, writer: writer, from: plan.window.start, upTo: outcome.audioLimit,
                    outcome: &outcome)
            try await Task.sleep(for: .milliseconds(2))
        }
        try await writer.finish(at: outcome.end)
        return outcome
    }

    private func feedAudio(
        _ audio: inout AudioSequence, writer: MovieWriter, from start: Rational, upTo limit: Rational,
        outcome: inout ConversionOutcome
    ) throws {
        while !outcome.audioFinished {
            guard let packet = try audio.peek(), packet.time < outcome.audioLimit else {
                writer.finishAudio()
                outcome.audioFinished = true
                return
            }
            if start > .zero, packet.end <= start {
                audio.pop()
                continue
            }
            guard packet.time < limit, writer.wantsAudio else { return }
            var shifted = packet
            shifted.time = packet.time - start
            try writer.append(shifted)
            outcome.audioChannels = packet.info.channels
            audio.pop()
        }
    }
}
