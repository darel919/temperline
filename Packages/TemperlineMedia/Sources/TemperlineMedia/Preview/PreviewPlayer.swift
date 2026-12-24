// SPDX-License-Identifier: AGPL-3.0-only

import AVFoundation
import Foundation
import TemperlineRust

public actor PreviewPlayer {
    private let queue = DispatchSerialQueue(label: "temperline.preview", qos: .userInitiated)
    private let sinks: PreviewSinks
    private let synchroniser = AVSampleBufferRenderSynchronizer()
    private var source: PreviewSource?
    private var session: PreviewSession?
    private var pump: Task<Void, Never>?
    private var position = Rational.zero
    private var playing = false
    private let onReduced: @Sendable (Bool) -> Void
    private let onHistograms: @Sendable (Histogram, Histogram) -> Void
    private var histogramTime = Date.distantPast
    private var motion = PreviewMotion()
    private let onFailure: @Sendable (any Error) -> Void
    private let onStabilising: @Sendable (Bool) -> Void
    private let onEnded: @Sendable () -> Void

    private static let lead = 0.35

    public nonisolated var unownedExecutor: UnownedSerialExecutor {
        queue.asUnownedSerialExecutor()
    }

    public init(
        sinks: PreviewSinks, onReduced: @escaping @Sendable (Bool) -> Void = { _ in },
        onHistograms: @escaping @Sendable (Histogram, Histogram) -> Void = { _, _ in },
        onStabilising: @escaping @Sendable (Bool) -> Void = { _ in },
        onFailure: @escaping @Sendable (any Error) -> Void = { _ in },
        onEnded: @escaping @Sendable () -> Void = {}
    ) {
        self.onEnded = onEnded
        self.onFailure = onFailure
        self.onStabilising = onStabilising
        self.onHistograms = onHistograms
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

    public func load(_ next: PreviewSource) throws {
        halt()
        session = nil
        source = next
        position = .zero
        try showStill()
    }

    public func update(_ next: PreviewSource) throws {
        guard source?.url == next.url, session != nil else { return try load(next) }
        source = next
        let rebuilt = try discardingUnreadableSession { try configure(next) }
        if rebuilt {
            if playing {
                park()
                play()
            } else {
                try showStill()
            }
        } else if !playing {
            try show { try $0.player.refresh(at: position.rustTime) }
        }
    }

    public func play() {
        guard !playing, let source else { return }
        if position.seconds >= source.info.duration.seconds - 0.2 { position = .zero }
        playing = true
        let start = position
        flush()
        pump = Task { await run(from: start) }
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
        session = nil
        source = nil
        sinks.processed.flush()
        sinks.original.flush()
    }

    private func openSession() throws {
        guard session == nil, let source else { return }
        try discardingUnreadableSession {
            session = try PreviewSession(url: source.url, isPAL: source.analysis.info.raster.isPAL)
            _ = try configure(source)
        }
    }

    private func discardingUnreadableSession<T>(_ work: () throws -> T) throws -> T {
        do {
            return try EngineWork.translated(work)
        } catch {
            if SourceLoss.isReadFailure(error) { discardSession() }
            throw error
        }
    }

    private func discardSession() {
        session = nil
        cancelMotionAnalysis()
    }

    private func configure(_ source: PreviewSource) throws -> Bool {
        guard let session else { return false }
        let change = try session.configure(source)
        try stabilise(source, session: session, needsMotion: change.needsMotion)
        return change.rebuilt
    }

    private func stabilise(_ source: PreviewSource, session: PreviewSession, needsMotion: Bool) throws {
        let key = source.motionKey
        if (source.settings.stabilisation ?? 0) <= 0 || motion.running.map({ $0.key != key }) == true {
            cancelMotionAnalysis()
        }
        guard needsMotion else { return }
        if let known = motion.known, known.key == key {
            return try session.player.setMotion(known.motion)
        }
        guard motion.running == nil else { return }
        onStabilising(true)
        let id = UUID()
        let task = PreviewMotion.analysis(of: session.recording, source: source) { [weak self] result in
            await self?.finishMotionAnalysis(id, result)
        }
        motion.running = PreviewMotion.Running(key: key, id: id, task: task)
    }

    private func finishMotionAnalysis(_ id: UUID, _ result: Result<RustMotion, any Error>) {
        guard let finished = motion.running, finished.id == id else { return }
        motion.running = nil
        onStabilising(false)
        guard let source, let session, source.motionKey == finished.key else { return }
        do {
            let found = try EngineWork.translated { try result.get() }
            motion.known = (finished.key, found)
            try EngineWork.translated { try session.player.setMotion(found) }
            if !playing { try showStill() }
        } catch {
            if SourceLoss.isReadFailure(error) { discardSession() }
            onFailure(error)
        }
    }

    private func cancelMotionAnalysis() {
        if motion.cancel() { onStabilising(false) }
    }

    private func park() {
        let time = currentTime
        halt()
        position = time
    }

    private func halt() {
        playing = false
        pump?.cancel()
        pump = nil
        stopPlayer()
        synchroniser.rate = 0
    }

    private func stopPlayer() {
        do {
            try EngineWork.translated { try session?.player.stop() }
        } catch {
            onFailure(error)
        }
    }

    private func flush() {
        sinks.processed.flush()
        sinks.original.flush()
        sinks.audio.flush()
    }

    private func showStill() throws {
        try show { try $0.player.still(at: position.rustTime) }
    }

    private func show(_ render: (PreviewSession) throws -> Void) throws {
        try openSession()
        guard var session else { return }
        let (processed, original) = try discardingUnreadableSession {
            try render(session)
            return (try session.frames(.after).last, try session.frames(.before).last)
        }
        self.session = session
        flush()
        if let processed { try present(processed, on: sinks.processed, at: .zero) }
        if let original { try present(original, on: sinks.original, at: .zero) }
        synchroniser.setRate(0, time: .zero)
        if let processed, let original { report(processed: processed, original: original) }
    }

    private func report(processed: RenderedFrame?, original: RenderedFrame) {
        guard let processed, Date.now.timeIntervalSince(histogramTime) >= 0.2 || !playing else { return }
        histogramTime = .now
        onHistograms(
            Histogram(eightBitBiPlanar: processed.pixelBuffer), Histogram(eightBitBiPlanar: original.pixelBuffer))
    }

    private func run(from start: Rational) async {
        guard !Task.isCancelled else { return }
        var audioFormat: CMAudioFormatDescription?
        var started = false
        var late = 0
        var shown = start
        do {
            try openSession()
            guard var session else { return }
            try session.player.start(at: start.rustTime)
            var more = true
            while more {
                await Task.yield()
                try Task.checkCancellation()
                more = try session.player.step()
                let original = try session.frames(.before).first
                let processed = try session.frames(.after)
                if let original {
                    try feedAudio(session.player, until: original.presentationTime + Rational(1), format: &audioFormat)
                    report(processed: processed.last, original: original)
                    try present(original, on: sinks.original, at: original.presentationTime)
                    shown = max(shown, original.presentationTime)
                }
                for output in processed {
                    try present(output, on: sinks.processed, at: output.presentationTime)
                    shown = max(shown, output.presentationTime)
                }
                if !started, !processed.isEmpty {
                    startClock(at: start)
                    started = true
                }
                guard more, started, let original else { continue }
                let ahead = original.presentationTime.seconds - synchroniser.currentTime().seconds
                late = ahead < 0 ? late + 1 : max(0, late - 1)
                onReduced(late > 5)
                if ahead > Self.lead { try await Task.sleep(for: .seconds(ahead - Self.lead)) }
            }
            if !started { startClock(at: start) }
            let remaining = shown.seconds - synchroniser.currentTime().seconds
            if remaining > 0 { try await Task.sleep(for: .seconds(remaining)) }
            finishPlayback(at: shown)
        } catch {
            fail(error, at: shown)
        }
    }

    private func fail(_ error: any Error, at time: Rational) {
        guard !(error is CancellationError), !Task.isCancelled else { return }
        let failure = (error as? RustFailure).map(EngineWork.translation) ?? error
        guard SourceLoss.isReadFailure(failure) else { return onReduced(true) }
        discardSession()
        playing = false
        position = time
        synchroniser.rate = 0
        onFailure(failure)
        onEnded()
    }

    private func startClock(at time: Rational) {
        synchroniser.setRate(1, time: CMTime(value: time.numerator, timescale: CMTimeScale(time.denominator)))
    }

    private func feedAudio(_ player: RustPlayer, until: Rational, format: inout CMAudioFormatDescription?) throws {
        while sinks.audio.isReadyForMoreMediaData, let packet = try player.nextAudio(until: until.rustTime) {
            let found = try format ?? AudioSamples.format(for: AudioInfo(packet.format))
            format = found
            sinks.audio.enqueue(try AudioSamples.buffer(packet, format: found))
        }
    }

    private func finishPlayback(at time: Rational) {
        guard playing, !Task.isCancelled else { return }
        playing = false
        position = time
        synchroniser.rate = 0
        onEnded()
        guard source?.rendersFullQualityStill == true else { return }
        do { try showStill() } catch { onFailure(error) }
    }

    private func present(_ frame: RenderedFrame, on renderer: AVSampleBufferVideoRenderer, at time: Rational) throws {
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
