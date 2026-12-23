// SPDX-License-Identifier: AGPL-3.0-only

import AVFoundation
import Foundation
import TemperlineAnalysis
import TemperlineEngine
import TemperlineMPEG

struct ConversionPlan: Sendable {
    var files: [MediaFile]
    var configuration: EngineConfiguration
    var format: VideoFormat
    var colour: ColourTableSource
    var noise: Float
    var framePeriod: Rational
    var expectedFrames: Int
    var duration: Rational
    var recordedAt: Date?
    var window: TrimWindow
    var audioEnd: Rational
    var stabilisation: StabilisationPlan
    var fileType: AVFileType { .mp4 }
    var fileExtension: String { "mp4" }
}

struct ConversionOutcome {
    var written = 0
    var end = Rational.zero
    var damaged = false
    var audioChannels: Int?
    var audioFinished = false
    let audioLimit: Rational
    private let start: Rational
    private let framePeriod: Rational
    private let configuration: EngineConfiguration
    private let format: VideoFormat

    init(plan: ConversionPlan) {
        framePeriod = plan.configuration.scan == .progressive ? plan.framePeriod : plan.framePeriod * Rational(1, 2)
        audioLimit = plan.audioEnd
        start = plan.window.start
        configuration = plan.configuration
        format = plan.format
    }

    mutating func record(_ frame: RenderedFrame) {
        written += 1
        end = max(end, frame.presentationTime - start + framePeriod)
    }

    var expectation: OutputExpectation {
        OutputExpectation(
            frames: written, duration: end, size: configuration.output, format: format,
            isPAL: configuration.source.isPAL, audioChannels: audioChannels)
    }
}

extension ConversionJob {
    func prepare(_ request: ConversionRequest) async throws -> ConversionPlan {
        guard let first = request.sources.first,
            request.sources.allSatisfy({ FileManager.default.fileExists(atPath: $0.path) })
        else { throw ConversionError.sourceMissing }
        let files = try request.sources.map { try MediaFile(url: $0) }
        let head = files[0].info
        guard files.allSatisfy({ $0.info.raster == head.raster && $0.info.frameRate == head.frameRate && $0.info.audio == head.audio })
        else { throw ConversionError.mismatchedParts }
        if files.contains(where: \.info.usesRepeatFirstField) { throw ConversionError.unsupportedFilmCadence }
        let analysis: ClipAnalysis
        if let known = request.analysis {
            analysis = known
        } else {
            analysis = try await ClipAnalyzer.analyse(first)
        }
        let info = request.clip.applied(to: analysis.info)
        let output = OutputSizing.size(raster: info.raster, shape: info.shape, setting: request.settings.size)
        let configuration = EngineConfiguration(
            source: info.raster, output: output, scan: info.scan, tenBit: request.settings.format == .hevc,
            detail: request.settings.detail, remaster: request.clip.remaster)
        let total = files.reduce(Rational.zero) { $0 + $1.info.duration }
        let framePeriod = Rational(info.frameRate.denominator, info.frameRate.numerator)
        let perFrame: Int64 = info.scan == .progressive ? 1 : 2
        let outputPeriod = framePeriod * Rational(1, perFrame)
        let window = TrimWindow(request.clip.trim, total: total, period: outputPeriod)
        let duration = (window.end ?? total) - window.start
        let count = duration * info.frameRate
        let modified = try? first.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate
        let recorded = RecordingDateResolver.resolve(inStream: request.recordedAt, sourceModified: modified)
        var stabilisation = StabilisationPlan.off
        if let strength = request.clip.stabilisation, strength > 0 {
            stabilisation = try await MotionAnalyzer.analyse(files, info: info, gate: gate).plan(strength: strength)
        }
        return ConversionPlan(
            files: files, configuration: configuration, format: request.settings.format,
            colour: ColourTableSource(plan: analysis.colour, manual: request.clip.manualAdjustment),
            noise: 0.008, framePeriod: framePeriod,
            expectedFrames: Int(count.numerator / count.denominator * perFrame), duration: duration,
            recordedAt: recorded?.date, window: window,
            audioEnd: window.end ?? total + Rational(1, 10),
            stabilisation: stabilisation)
    }
}
