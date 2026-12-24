// SPDX-License-Identifier: AGPL-3.0-only

import AVFoundation
import Foundation
import Synchronization
import TemperlineRust
import Testing

@testable import TemperlineMedia

private let unchanged: ClipSettings = {
    var settings = ClipSettings.default
    settings.autoColour = false
    return settings
}()

@Suite(.enabled(if: ffmpegPath != nil), .serialized)
struct PreviewPlayerTests {
    @MainActor @Test func playerStillAnswersWhenPlaybackFallsBehind() async throws {
        let folder = try scratch()
        defer { try? FileManager.default.removeItem(at: folder) }
        let url = try clip(in: folder, name: "slow", seconds: 6)
        let analysis = try await ClipAnalyzer.analyse(url)
        let sinks = PreviewSinks(
            processed: AVSampleBufferDisplayLayer().sampleBufferRenderer,
            original: AVSampleBufferDisplayLayer().sampleBufferRenderer,
            audio: AVSampleBufferAudioRenderer())
        let player = PreviewPlayer(
            sinks: sinks, onReduced: { _ in Thread.sleep(forTimeInterval: 0.1) })
        try await player.load(
            PreviewSource(
                url: url, analysis: analysis, settings: unchanged, size: .hd720,
                detail: .off))

        await player.play()
        try await Task.sleep(for: .seconds(1))
        let asked = ContinuousClock.now
        _ = await player.currentTime
        let waited = ContinuousClock.now - asked
        await player.stop()

        #expect(waited < .seconds(1))
    }

    @MainActor @Test func playingAgainAtTheEndStartsOver() async throws {
        let folder = try scratch()
        defer { try? FileManager.default.removeItem(at: folder) }
        let url = try clip(in: folder, name: "short", seconds: 2)
        let analysis = try await ClipAnalyzer.analyse(url)
        let sinks = PreviewSinks(
            processed: AVSampleBufferDisplayLayer().sampleBufferRenderer,
            original: AVSampleBufferDisplayLayer().sampleBufferRenderer,
            audio: AVSampleBufferAudioRenderer())
        let player = PreviewPlayer(sinks: sinks)
        try await player.load(
            PreviewSource(
                url: url, analysis: analysis, settings: unchanged, size: .hd720, detail: .off))

        await player.play()
        try await Task.sleep(for: .seconds(4))
        await player.play()
        try await Task.sleep(for: .milliseconds(500))
        let restarted = await player.currentTime.seconds
        await player.stop()

        #expect(restarted < 1.5)
    }

    @MainActor @Test func playbackEndingLeavesAFreshStill() async throws {
        let folder = try scratch()
        defer { try? FileManager.default.removeItem(at: folder) }
        let url = try clip(in: folder, name: "ends", seconds: 2)
        let analysis = try await ClipAnalyzer.analyse(url)
        let sinks = PreviewSinks(
            processed: AVSampleBufferDisplayLayer().sampleBufferRenderer,
            original: AVSampleBufferDisplayLayer().sampleBufferRenderer,
            audio: AVSampleBufferAudioRenderer())
        let stillsAfterEnd = Mutex<Int?>(nil)
        let player = PreviewPlayer(
            sinks: sinks,
            onHistograms: { _, _ in stillsAfterEnd.withLock { $0 = $0.map { $0 + 1 } } },
            onEnded: { stillsAfterEnd.withLock { $0 = 0 } })
        try await player.load(
            PreviewSource(
                url: url, analysis: analysis, settings: unchanged, size: .hd720, detail: .off))

        await player.play()
        let deadline = ContinuousClock.now + .seconds(30)
        while stillsAfterEnd.withLock({ $0 }) == nil, ContinuousClock.now < deadline {
            try await Task.sleep(for: .milliseconds(100))
        }
        _ = await player.currentTime
        let stills = stillsAfterEnd.withLock { $0 }
        await player.stop()

        #expect(stills == 1)
    }

    @MainActor @Test func scrubbingWhilePlayingLeavesOnePlaybackLoop() async throws {
        let folder = try scratch()
        defer { try? FileManager.default.removeItem(at: folder) }
        let url = try clip(in: folder, name: "scrub", seconds: 8)
        let analysis = try await ClipAnalyzer.analyse(url)
        let sinks = PreviewSinks(
            processed: AVSampleBufferDisplayLayer().sampleBufferRenderer,
            original: AVSampleBufferDisplayLayer().sampleBufferRenderer,
            audio: AVSampleBufferAudioRenderer())
        let frames = Mutex(0)
        let player = PreviewPlayer(
            sinks: sinks, onReduced: { _ in frames.withLock { $0 += 1 } })
        try await player.load(
            PreviewSource(
                url: url, analysis: analysis, settings: unchanged, size: .hd720, detail: .off))

        await player.play()
        try await Task.sleep(for: .milliseconds(500))
        var drags: [Task<Void, Never>] = []
        for index in 0..<40 {
            drags.append(Task { try? await player.seek(to: Rational(Int64(index) * 9_000, 90_000)) })
            try await Task.sleep(for: .milliseconds(index.isMultiple(of: 3) ? 1 : 16))
        }
        for drag in drags { await drag.value }
        try await Task.sleep(for: .milliseconds(500))
        let resumed = await player.currentTime.seconds
        try await Task.sleep(for: .milliseconds(500))
        let later = await player.currentTime.seconds
        await player.pause()
        let paused = frames.withLock { $0 }
        try await Task.sleep(for: .milliseconds(800))

        #expect(later > resumed)
        #expect(frames.withLock { $0 } == paused)
        await player.stop()
    }

    @MainActor @Test func changingSizeWhilePlayingKeepsThePlace() async throws {
        let folder = try scratch()
        defer { try? FileManager.default.removeItem(at: folder) }
        let url = try clip(in: folder, name: "resize", seconds: 8)
        let analysis = try await ClipAnalyzer.analyse(url)
        let sinks = PreviewSinks(
            processed: AVSampleBufferDisplayLayer().sampleBufferRenderer,
            original: AVSampleBufferDisplayLayer().sampleBufferRenderer,
            audio: AVSampleBufferAudioRenderer())
        let player = PreviewPlayer(sinks: sinks)
        var source = PreviewSource(
            url: url, analysis: analysis, settings: unchanged, size: .hd720, detail: .off)
        try await player.load(source)

        await player.play()
        try await Task.sleep(for: .seconds(2))
        source.size = .hd1080
        try await player.update(source)
        let resumed = await player.currentTime.seconds
        await player.stop()

        #expect(resumed > 1)
    }
}

@Suite(.enabled(if: ffmpegPath != nil), .serialized)
struct PreviewSessionTests {
    @Test(arguments: [(true, false, 1280), (true, true, 1280), (false, true, 1024)])
    func aPausedDraftIsFullQualityOnlyWhenRemastering(remaster: Bool, autoColour: Bool, width: Int) async throws {
        let folder = try scratch()
        defer { try? FileManager.default.removeItem(at: folder) }
        let url = try clip(in: folder, name: "still", seconds: 1)
        var settings = ClipSettings.default
        settings.remaster = remaster
        settings.autoColour = autoColour
        var session = try PreviewSession(url: url, isPAL: true)
        _ = try session.configure(
            PreviewSource(
                url: url, analysis: try await ClipAnalyzer.analyse(url), settings: settings, size: .hd720,
                detail: .off))
        try session.player.still(at: RustTime(numerator: 1, denominator: 2))
        let shown = try #require(try session.frames(.after).last)
        #expect(CVPixelBufferGetWidth(shown.pixelBuffer) == width)
    }
}
