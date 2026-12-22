// SPDX-License-Identifier: AGPL-3.0-only

import AVFoundation
import Foundation
import TemperlineAnalysis
import TemperlineEngine
import TemperlineMPEG

public struct PreviewSource: Sendable {
    public var url: URL
    public var info: ClipInfo
    public var colour: ColourPlan
    public var manual: ManualAdjustment
    public var size: SizeSetting
    public var detail: DetailLevel

    public init(
        url: URL, info: ClipInfo, colour: ColourPlan, manual: ManualAdjustment, size: SizeSetting, detail: DetailLevel
    ) {
        self.url = url
        self.info = info
        self.colour = colour
        self.manual = manual
        self.size = size
        self.detail = detail
    }

    var configuration: EngineConfiguration {
        EngineConfiguration(
            source: info.raster, output: OutputSizing.size(raster: info.raster, shape: info.shape, setting: size),
            scan: info.scan, tenBit: false, detail: detail)
    }
}

public struct PreviewSinks: @unchecked Sendable {
    public let processed: AVSampleBufferVideoRenderer
    public let original: AVSampleBufferVideoRenderer
    public let audio: AVSampleBufferAudioRenderer

    public init(
        processed: AVSampleBufferVideoRenderer, original: AVSampleBufferVideoRenderer, audio: AVSampleBufferAudioRenderer
    ) {
        self.processed = processed
        self.original = original
        self.audio = audio
    }
}

public actor PreviewPlayer {
    private let context: MetalContext
    private let sinks: PreviewSinks
    private let synchroniser = AVSampleBufferRenderSynchronizer()
    private var source: PreviewSource?
    private var tables: ColourTableSource?
    private var file: MediaFile?
    private var engine: VideoEngine?
    private var originalEngine: VideoEngine?
    private var pump: Task<Void, Never>?
    private var position = Rational.zero
    private var playing = false
    private let onReduced: @Sendable (Bool) -> Void
    private let onHistograms: @Sendable (Histogram, Histogram) -> Void
    private var histogramTime = Date.distantPast

    private static let lead = 0.35

    public init(
        context: MetalContext, sinks: PreviewSinks, onReduced: @escaping @Sendable (Bool) -> Void = { _ in },
        onHistograms: @escaping @Sendable (Histogram, Histogram) -> Void = { _, _ in }
    ) {
        self.onHistograms = onHistograms
        self.context = context
        self.sinks = sinks
        self.onReduced = onReduced
        synchroniser.addRenderer(sinks.processed)
        synchroniser.addRenderer(sinks.original)
        synchroniser.addRenderer(sinks.audio)
    }

    public var currentTime: Rational {
        guard playing else { return position }
        let seconds = synchroniser.currentTime().seconds
        return Rational(Int64(max(seconds, 0) * 90_000), 90_000)
    }

    public func showExported(_ frame: RenderedFrame) async throws {
        await halt()
        try present(frame, on: sinks.processed, at: .zero)
    }

    private func report(processed: RenderedFrame?, original: RenderedFrame) throws {
        guard let processed, Date.now.timeIntervalSince(histogramTime) >= 0.2 || !playing else { return }
        histogramTime = .now
        try processed.wait()
        try original.wait()
        guard processed.isEightBit, original.isEightBit else { return }
        onHistograms(
            Histogram(eightBitBiPlanar: processed.pixelBuffer), Histogram(eightBitBiPlanar: original.pixelBuffer))
    }

    public func load(_ next: PreviewSource) async throws {
        await halt()
        let file = try MediaFile(url: next.url)
        self.file = file
        source = next
        tables = ColourTableSource(plan: next.colour, manual: next.manual)
        try makeEngines(next)
        position = .zero
        try showStill()
    }

    public func update(_ next: PreviewSource) async throws {
        guard let current = source, current.url == next.url else { return try await load(next) }
        let rebuild = current.configuration != next.configuration
        source = next
        tables?.update(plan: next.colour, manual: next.manual)
        if rebuild {
            let wasPlaying = playing
            await halt()
            try makeEngines(next)
            if wasPlaying { play() } else { try showStill() }
        } else if !playing {
            guard let frame = try engine?.renderLastAgain() else { return try showStill() }
            try present(frame, on: sinks.processed, at: .zero)
        }
    }

    public func play() {
        guard !playing, let file else { return }
        playing = true
        let start = position
        flush()
        pump = Task { await run(file, from: start) }
    }

    public func pause() async {
        let time = currentTime
        await halt()
        position = time
    }

    public func seek(to time: Rational) async throws {
        let wasPlaying = playing
        await halt()
        position = max(time, .zero)
        if wasPlaying { play() } else { try showStill() }
    }

    public func step(by frames: Int) async throws {
        guard let source else { return }
        let fields = source.info.scan == .progressive ? 1 : 2
        let period = Rational(source.info.frameRate.denominator, source.info.frameRate.numerator * Int64(fields))
        await pause()
        try await seek(to: position + period * Rational(Int64(frames)))
    }

    public func stop() async {
        await halt()
        file = nil
        source = nil
        engine = nil
        originalEngine = nil
        sinks.processed.flush()
        sinks.original.flush()
    }

    private func makeEngines(_ source: PreviewSource) throws {
        let engine = try VideoEngine(context: context, configuration: source.configuration)
        let tables = tables
        engine.setColour { tables?.table(at: $0) ?? .identity }
        self.engine = engine
        var original = source.configuration
        original.detail = .off
        originalEngine = try VideoEngine(context: context, configuration: original)
    }

    private func halt() async {
        playing = false
        pump?.cancel()
        await pump?.value
        pump = nil
        synchroniser.rate = 0
    }

    private func flush() {
        sinks.processed.flush()
        sinks.original.flush()
        sinks.audio.flush()
    }

    private func showStill() throws {
        guard let file, let engine, let originalEngine, let source else { return }
        var reader = file.video(from: position)
        var last: VideoFrame?
        var rendered: [RenderedFrame] = []
        let period = Rational(source.info.frameRate.denominator, source.info.frameRate.numerator)
        while let frame = try reader.next() {
            last = frame
            rendered += try engine.process(frame, framePeriod: period)
            if frame.presentationTime >= position, !rendered.isEmpty { break }
        }
        rendered += try engine.finish()
        flush()
        let chosen = rendered.first { $0.presentationTime >= position } ?? rendered.last
        if let chosen { try present(chosen, on: sinks.processed, at: .zero) }
        if let last { try present(try originalEngine.renderOriginal(last), on: sinks.original, at: .zero) }
        synchroniser.setRate(0, time: .zero)
        if let chosen, let last { try report(processed: chosen, original: try originalEngine.renderOriginal(last)) }
    }

    private func run(_ file: MediaFile, from start: Rational) async {
        guard let engine, let originalEngine, let source else { return }
        var video = file.video(from: start)
        var audio = file.audio(from: start)
        let period = Rational(source.info.frameRate.denominator, source.info.frameRate.numerator)
        var audioFormat: CMAudioFormatDescription?
        var heldAudio: AudioPacket?
        var started = false
        var late = 0
        do {
            while !Task.isCancelled, let frame = try video.next() {
                if frame.presentationTime < start { continue }
                let rendered = try engine.process(frame, framePeriod: period)
                let original = try originalEngine.renderOriginal(frame)
                while let packet = try heldAudio ?? audio.next() {
                    heldAudio = packet
                    if packet.time < start { heldAudio = nil; continue }
                    if packet.time > frame.presentationTime + Rational(1) || !sinks.audio.isReadyForMoreMediaData { break }
                    audioFormat = try audioFormat ?? AudioSamples.format(for: packet.info)
                    if let audioFormat { sinks.audio.enqueue(try AudioSamples.buffer(packet, format: audioFormat)) }
                    heldAudio = nil
                }
                try report(processed: rendered.last, original: original)
                try present(original, on: sinks.original, at: original.presentationTime)
                for output in rendered { try present(output, on: sinks.processed, at: output.presentationTime) }
                if !started, !rendered.isEmpty {
                    synchroniser.setRate(1, time: CMTime(value: start.numerator, timescale: CMTimeScale(start.denominator)))
                    started = true
                }
                guard started else { continue }
                let ahead = frame.presentationTime.seconds - synchroniser.currentTime().seconds
                late = ahead < 0 ? late + 1 : max(0, late - 1)
                onReduced(late > 5)
                if ahead > Self.lead { try await Task.sleep(for: .seconds(ahead - Self.lead)) }
            }
        } catch {
            if !(error is CancellationError) { onReduced(true) }
        }
    }

    private func present(_ frame: RenderedFrame, on renderer: AVSampleBufferVideoRenderer, at time: Rational) throws {
        try frame.wait()
        var format: CMVideoFormatDescription?
        CMVideoFormatDescriptionCreateForImageBuffer(
            allocator: nil, imageBuffer: frame.pixelBuffer, formatDescriptionOut: &format)
        guard let format else { throw ConversionError.writerFailed("preview format") }
        var timing = CMSampleTimingInfo(
            duration: .invalid, presentationTimeStamp: CMTime(value: time.numerator, timescale: CMTimeScale(time.denominator)),
            decodeTimeStamp: .invalid)
        var sample: CMSampleBuffer?
        CMSampleBufferCreateReadyWithImageBuffer(
            allocator: nil, imageBuffer: frame.pixelBuffer, formatDescription: format, sampleTiming: &timing,
            sampleBufferOut: &sample)
        guard let sample else { throw ConversionError.writerFailed("preview sample") }
        if !playing { sample.setAttachments([.displayImmediately: true]) }
        renderer.enqueue(sample)
    }
}

private extension CMSampleBuffer {
    func setAttachments(_ values: [CMSampleBuffer.PerSampleAttachmentsDictionary.Key: Bool]) {
        for index in sampleAttachments.indices {
            for (key, value) in values { sampleAttachments[index][key] = value }
        }
    }
}
