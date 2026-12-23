// SPDX-License-Identifier: AGPL-3.0-only

import AVFoundation
import Foundation
import Synchronization
import TemperlineAnalysis
import TemperlineEngine
import TemperlineMPEG
import Testing

@testable import TemperlineMedia

@Suite(.enabled(if: ffmpegPath != nil), .serialized)
struct PreviewPlayerTests {
    @MainActor @Test func playerStillAnswersWhenPlaybackFallsBehind() async throws {
        let folder = try scratch()
        defer { try? FileManager.default.removeItem(at: folder) }
        let url = try clip(in: folder, name: "slow", seconds: 6)
        let inspected = try ClipAnalyzer.inspect(url)
        let sinks = PreviewSinks(
            processed: AVSampleBufferDisplayLayer().sampleBufferRenderer,
            original: AVSampleBufferDisplayLayer().sampleBufferRenderer,
            audio: AVSampleBufferAudioRenderer())
        let player = PreviewPlayer(
            context: try MetalContext(), sinks: sinks, onReduced: { _ in Thread.sleep(forTimeInterval: 0.1) })
        try await player.load(
            PreviewSource(
                url: url, info: inspected.info, colour: ColourPlan(shots: []), manual: ClipSettings.default.manualAdjustment, size: .hd720,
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
        let inspected = try ClipAnalyzer.inspect(url)
        let sinks = PreviewSinks(
            processed: AVSampleBufferDisplayLayer().sampleBufferRenderer,
            original: AVSampleBufferDisplayLayer().sampleBufferRenderer,
            audio: AVSampleBufferAudioRenderer())
        let player = PreviewPlayer(context: try MetalContext(), sinks: sinks)
        try await player.load(
            PreviewSource(
                url: url, info: inspected.info, colour: ColourPlan(shots: []),
                manual: ClipSettings.default.manualAdjustment, size: .hd720, detail: .off))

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
        let inspected = try ClipAnalyzer.inspect(url)
        let sinks = PreviewSinks(
            processed: AVSampleBufferDisplayLayer().sampleBufferRenderer,
            original: AVSampleBufferDisplayLayer().sampleBufferRenderer,
            audio: AVSampleBufferAudioRenderer())
        let stillsAfterEnd = Mutex<Int?>(nil)
        let player = PreviewPlayer(
            context: try MetalContext(), sinks: sinks,
            onHistograms: { _, _ in stillsAfterEnd.withLock { $0 = $0.map { $0 + 1 } } },
            onEnded: { stillsAfterEnd.withLock { $0 = 0 } })
        try await player.load(
            PreviewSource(
                url: url, info: inspected.info, colour: ColourPlan(shots: []),
                manual: ClipSettings.default.manualAdjustment, size: .hd720, detail: .off))

        await player.play()
        try await Task.sleep(for: .seconds(4))
        let stills = stillsAfterEnd.withLock { $0 }
        await player.stop()

        #expect(stills == 1)
    }

    @MainActor @Test func scrubbingWhilePlayingLeavesOnePlaybackLoop() async throws {
        let folder = try scratch()
        defer { try? FileManager.default.removeItem(at: folder) }
        let url = try clip(in: folder, name: "scrub", seconds: 8)
        let inspected = try ClipAnalyzer.inspect(url)
        let sinks = PreviewSinks(
            processed: AVSampleBufferDisplayLayer().sampleBufferRenderer,
            original: AVSampleBufferDisplayLayer().sampleBufferRenderer,
            audio: AVSampleBufferAudioRenderer())
        let frames = Mutex(0)
        let player = PreviewPlayer(
            context: try MetalContext(), sinks: sinks, onReduced: { _ in frames.withLock { $0 += 1 } })
        try await player.load(
            PreviewSource(
                url: url, info: inspected.info, colour: ColourPlan(shots: []),
                manual: ClipSettings.default.manualAdjustment, size: .hd720, detail: .off))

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
        let inspected = try ClipAnalyzer.inspect(url)
        let sinks = PreviewSinks(
            processed: AVSampleBufferDisplayLayer().sampleBufferRenderer,
            original: AVSampleBufferDisplayLayer().sampleBufferRenderer,
            audio: AVSampleBufferAudioRenderer())
        let player = PreviewPlayer(context: try MetalContext(), sinks: sinks)
        var source = PreviewSource(
            url: url, info: inspected.info, colour: ColourPlan(shots: []),
            manual: ClipSettings.default.manualAdjustment, size: .hd720, detail: .off)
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

@Test func remasterFollowsTheClipNotAutoColour() {
    let info = ClipInfo(
        raster: Raster(width: 720, height: 576), frameRate: Rational(25), shape: .sixteenByNine, scan: .topFirst,
        scanSource: .stream, duration: Rational(1), audio: nil)
    func source(autoColour: Bool, remaster: Bool) -> PreviewSource {
        PreviewSource(
            url: URL(fileURLWithPath: "/clip.mpg"), info: info, colour: ColourPlan(shots: []),
            manual: ManualAdjustment(autoColour: autoColour), size: .hd720, detail: .off, remaster: remaster)
    }
    #expect(source(autoColour: false, remaster: true).configuration.remaster)
    #expect(!source(autoColour: true, remaster: false).configuration.remaster)
}

@Test func draftPreviewPausesOnAFullQualityStillWhenRemastering() {
    let info = ClipInfo(
        raster: Raster(width: 720, height: 576), frameRate: Rational(25), shape: .sixteenByNine, scan: .topFirst,
        scanSource: .stream, duration: Rational(1), audio: nil)
    func source(remaster: Bool, fullQuality: Bool) -> PreviewSource {
        PreviewSource(
            url: URL(fileURLWithPath: "/clip.mpg"), info: info, colour: ColourPlan(shots: []),
            manual: ClipSettings.default.manualAdjustment, size: .hd720, detail: .off, remaster: remaster,
            fullQuality: fullQuality)
    }
    let draft = source(remaster: true, fullQuality: false)
    #expect(draft.configuration.draft)
    #expect(draft.rendersFullQualityStill)
    #expect(!draft.stillConfiguration.draft)
    #expect(draft.stillConfiguration.remaster)
    #expect(!source(remaster: false, fullQuality: false).rendersFullQualityStill)
    #expect(!source(remaster: true, fullQuality: true).rendersFullQualityStill)
}

