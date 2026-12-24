// SPDX-License-Identifier: AGPL-3.0-only

import AVFoundation
import Foundation
import Synchronization
import TemperlineRust
import Testing

@testable import TemperlineMedia

@Suite(.enabled(if: ffmpegPath != nil), .serialized)
struct ReadFailureTests {
    @Test func aFailedReadIsNotReportedAsDamage() throws {
        let missing = FileManager.default.temporaryDirectory.appending(path: "\(UUID().uuidString).mpg")
        do {
            _ = try EngineWork.translated { try RustRecording(urls: [missing]) }
            Issue.record("a missing file opened")
        } catch let error as MediaError {
            #expect(error != .unreadable)
        }
    }

    @MainActor @Test func thePreviewRecoversAfterOneReadFailure() async throws {
        let folder = try scratch()
        defer { try? FileManager.default.removeItem(at: folder) }
        let url = try clip(in: folder, name: "pulled", seconds: 8)
        let analysis = try await ClipAnalyzer.analyse(url)
        let sinks = PreviewSinks(
            processed: AVSampleBufferDisplayLayer().sampleBufferRenderer,
            original: AVSampleBufferDisplayLayer().sampleBufferRenderer,
            audio: AVSampleBufferAudioRenderer())
        let alerts = Mutex(0)
        let player = PreviewPlayer(sinks: sinks, onFailure: { _ in alerts.withLock { $0 += 1 } })
        var settings = ClipSettings.default
        settings.autoColour = false
        try await player.load(
            PreviewSource(url: url, analysis: analysis, settings: settings, size: .hd720, detail: .off))
        let contents = try Data(contentsOf: url)
        let file = try FileHandle(forWritingTo: url)
        defer { try? file.close() }

        try file.truncate(atOffset: 0)
        await #expect(throws: (any Error).self) { try await player.seek(to: Rational(6)) }
        try file.write(contentsOf: contents)
        await player.pause()

        try await player.seek(to: Rational(2))
        await player.stop()
        #expect(alerts.withLock { $0 } == 0)
    }
}

@Suite struct SourceLossTests {
    @Test func aRemovedSourceIsToldApartFromADamagedOne() throws {
        let folder = try scratch()
        defer { try? FileManager.default.removeItem(at: folder) }
        let present = folder.appending(path: "tape.mpg")
        try Data([0]).write(to: present)
        #expect(!SourceLoss.isGone(present, volume: folder))
        #expect(SourceLoss.isGone(folder.appending(path: "gone.mpg"), volume: folder))
        #expect(SourceLoss.isGone(present, volume: folder.appending(path: "gone")))
        #expect(SourceLoss.isInside(present, volume: folder))
        #expect(!SourceLoss.isInside(present, volume: folder.appending(path: "other")))
        #expect(SourceLoss.isReadFailure(MediaError.readFailed))
        #expect(SourceLoss.isReadFailure(ConversionError.sourceMissing))
        #expect(!SourceLoss.isReadFailure(MediaError.unreadable))
    }
}
