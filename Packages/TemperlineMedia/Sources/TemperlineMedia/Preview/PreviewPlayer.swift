// SPDX-License-Identifier: AGPL-3.0-only

import AVFoundation
import Foundation
import TemperlineAnalysis
import TemperlineEngine
import TemperlineMPEG

public actor PreviewPlayer {
    private let context: MetalContext
    private let sinks: PreviewSinks
    private let synchroniser = AVSampleBufferRenderSynchronizer()
    private var source: PreviewSource?
    private var tables: ColourTableSource?
    private var file: MediaFile?
    private var engine: VideoEngine?
    private var stillEngine: VideoEngine?
    private var originalEngine: VideoEngine?
    private var pump: Task<Void, Never>?
    private var position = Rational.zero
    private var playing = false
    private let onReduced: @Sendable (Bool) -> Void
    private let onHistograms: @Sendable (Histogram, Histogram) -> Void
    private var histogramTime = Date.distantPast
    private let stabilisation = StabilisationSource()
    private var motion: (key: MotionKey, analysis: MotionAnalysis)?
    private var motionTask: (key: MotionKey, id: UUID, task: Task<Void, Never>)?
    private let onFailure: @Sendable (any Error) -> Void
    private let onStabilising: @Sendable (Bool) -> Void
    private let onEnded: @Sendable () -> Void

    private static let lead = 0.35

    public init(
        context: MetalContext, sinks: PreviewSinks, onReduced: @escaping @Sendable (Bool) -> Void = { _ in },
        onHistograms: @escaping @Sendable (Histogram, Histogram) -> Void = { _, _ in },
        onStabilising: @escaping @Sendable (Bool) -> Void = { _ in },
        onFailure: @escaping @Sendable (any Error) -> Void = { _ in },
        onEnded: @escaping @Sendable () -> Void = {}
    ) {
        self.onEnded = onEnded
        self.onFailure = onFailure
        self.onStabilising = onStabilising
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

    public func showExported(_ frame: RenderedFrame) throws {
        halt()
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

    public func load(_ next: PreviewSource) throws {
        halt()
        let file = try MediaFile(url: next.url)
        self.file = file
        source = next
        tables = ColourTableSource(plan: next.colour, manual: next.manual)
        applyStabilisation(next)
        try makeEngines(next)
        position = .zero
        try showStill()
    }

    public func update(_ next: PreviewSource) throws {
        guard let current = source, current.url == next.url else { return try load(next) }
        let rebuild = current.configuration != next.configuration
        source = next
        tables?.update(plan: next.colour, manual: next.manual)
        applyStabilisation(next)
        if rebuild {
            let wasPlaying = playing
            park()
            try makeEngines(next)
            if wasPlaying { play() } else { try showStill() }
        } else if !playing {
            guard let frame = try pausedEngine?.renderLastAgain() else { return try showStill() }
            try present(frame, on: sinks.processed, at: .zero)
        }
    }

    public func play() {
        guard !playing, let file else { return }
        if let source, position.seconds >= source.info.duration.seconds - 0.2 { position = .zero }
        playing = true
        let start = position
        flush()
        pump = Task { await run(file, from: start) }
    }

    public func pause() {
        guard playing else { return }
        park()
        do { try showStill() } catch { onFailure(error) }
    }

    public func seek(to time: Rational) throws {
        let wasPlaying = playing
        halt()
        position = max(time, .zero)
        if wasPlaying { play() } else { try showStill() }
    }

    public func step(by frames: Int) throws {
        guard let source else { return }
        let fields = source.info.scan == .progressive ? 1 : 2
        let period = Rational(source.info.frameRate.denominator, source.info.frameRate.numerator * Int64(fields))
        park()
        try seek(to: position + period * Rational(Int64(frames)))
    }

    public func stop() {
        halt()
        cancelMotionAnalysis()
        file = nil
        source = nil
        engine = nil
        stillEngine = nil
        originalEngine = nil
        sinks.processed.flush()
        sinks.original.flush()
    }

    private func applyStabilisation(_ source: PreviewSource) {
        guard let strength = source.stabilisation, strength > 0 else {
            cancelMotionAnalysis()
            return stabilisation.update(.off)
        }
        if let motion, motion.key == source.motionKey {
            return stabilisation.update(motion.analysis.plan(strength: strength))
        }
        stabilisation.update(.off)
        guard motionTask?.key != source.motionKey else { return }
        cancelMotionAnalysis()
        let key = source.motionKey
        let info = source.info
        onStabilising(true)
        let id = UUID()
        let task = Task.detached(priority: .userInitiated) { [weak self] in
            let result: Result<MotionAnalysis, any Error>
            do {
                result = .success(try await MotionAnalyzer.analyse([try MediaFile(url: key.url)], info: info))
            } catch {
                result = .failure(error)
            }
            await self?.finishMotionAnalysis(id, result)
        }
        motionTask = (key, id, task)
    }

    private func finishMotionAnalysis(_ id: UUID, _ result: Result<MotionAnalysis, any Error>) {
        guard let finished = motionTask, finished.id == id else { return }
        motionTask = nil
        onStabilising(false)
        guard let source, source.motionKey == finished.key, let strength = source.stabilisation else { return }
        do {
            let analysis = try result.get()
            motion = (finished.key, analysis)
            stabilisation.update(analysis.plan(strength: strength))
            if !playing { try showStill() }
        } catch {
            onFailure(error)
        }
    }

    private func cancelMotionAnalysis() {
        guard let motionTask else { return }
        motionTask.task.cancel()
        self.motionTask = nil
        onStabilising(false)
    }

    private var pausedEngine: VideoEngine? {
        stillEngine ?? engine
    }

    private func park() {
        let time = currentTime
        halt()
        position = time
    }

    private func makeEngines(_ source: PreviewSource) throws {
        engine = try makeEngine(source.configuration)
        stillEngine = source.rendersFullQualityStill ? try makeEngine(source.stillConfiguration) : nil
        var original = source.configuration
        original.detail = .off
        original.remaster = false
        originalEngine = try VideoEngine(context: context, configuration: original)
    }

    private func makeEngine(_ configuration: EngineConfiguration) throws -> VideoEngine {
        let engine = try VideoEngine(context: context, configuration: configuration)
        let tables = tables
        engine.setColour { tables?.table(at: $0) ?? .identity }
        let stabilisation = stabilisation
        engine.setStabilisation { stabilisation.correction(at: $0) }
        return engine
    }

    private func halt() {
        playing = false
        pump?.cancel()
        pump = nil
        engine?.reset()
        synchroniser.rate = 0
    }

    private func flush() {
        sinks.processed.flush()
        sinks.original.flush()
        sinks.audio.flush()
    }

    private func reached(_ frames: [RenderedFrame]) -> Bool {
        frames.contains { $0.presentationTime >= position }
    }

    private func showStill() throws {
        guard let file, let source, let still = pausedEngine, let originalEngine else { return }
        still.reset()
        var reader = file.video(from: position)
        var atPosition: VideoFrame?
        var last: VideoFrame?
        var rendered: [RenderedFrame] = []
        let period = Rational(source.info.frameRate.denominator, source.info.frameRate.numerator)
        while !reached(rendered), let frame = try reader.next() {
            last = frame
            if atPosition == nil, frame.presentationTime >= position { atPosition = frame }
            rendered += try still.process(frame, framePeriod: period, upTo: position)
        }
        if !reached(rendered) { rendered += try still.finish(upTo: position) }
        flush()
        let chosen = rendered.last
        if let chosen { try present(chosen, on: sinks.processed, at: .zero) }
        let original = try (atPosition ?? last).map { try originalEngine.renderOriginal($0) }
        if let original { try present(original, on: sinks.original, at: .zero) }
        synchroniser.setRate(0, time: .zero)
        if let chosen, let original { try report(processed: chosen, original: original) }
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
        var shown = start
        do {
            while !Task.isCancelled, let frame = try video.next() {
                await Task.yield()
                if Task.isCancelled { break }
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
                shown = frame.presentationTime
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
            try Task.checkCancellation()
            for output in try engine.finish() {
                try present(output, on: sinks.processed, at: output.presentationTime)
                shown = max(shown, output.presentationTime)
            }
            if !started { synchroniser.setRate(1, time: CMTime(value: start.numerator, timescale: CMTimeScale(start.denominator))) }
            let remaining = shown.seconds - synchroniser.currentTime().seconds
            if remaining > 0 { try await Task.sleep(for: .seconds(remaining)) }
            finishPlayback(at: shown)
        } catch {
            if !(error is CancellationError) { onReduced(true) }
        }
    }

    private func finishPlayback(at time: Rational) {
        guard playing, !Task.isCancelled else { return }
        playing = false
        position = time
        synchroniser.rate = 0
        onEnded()
        guard stillEngine != nil else { return }
        do { try showStill() } catch { onFailure(error) }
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
