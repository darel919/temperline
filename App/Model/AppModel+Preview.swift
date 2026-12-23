// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineAnalysis
import TemperlineEngine
import TemperlineMedia
import TemperlineMPEG

@MainActor
final class PreviewSurfaceHolder {
    var sinks: PreviewSinks?
    var onReady: ((PreviewSinks) -> Void)?

    func install(_ sinks: PreviewSinks) {
        self.sinks = sinks
        onReady?(sinks)
    }
}

extension AppModel {
    func ensureMetalContext() -> MetalContext? {
        if let metalContext { return metalContext }
        do {
            let context = try MetalContext()
            metalContext = context
            return context
        } catch {
            present(error)
            return nil
        }
    }

    func attachPreview(_ sinks: PreviewSinks) {
        guard let context = ensureMetalContext() else { return }
        preview = nil
        previewLoadedURL = nil
        previewReduced = false
        preview = PreviewPlayer(
            context: context, sinks: sinks,
            onReduced: { [weak self] reduced in
                Task { @MainActor in
                    self?.previewReduced = reduced
                    if reduced, self?.isPlaying == true {
                        await self?.batch?.setPreview(.droppingFrames)
                    }
                }
            },
            onHistograms: { [weak self] processed, original in
                Task { @MainActor in
                    self?.histogram = processed
                    self?.histogramOriginal = original
                }
            },
            onStabilising: { [weak self] busy in
                Task { @MainActor in self?.previewStabilising = busy }
            },
            onFailure: { [weak self] error in
                Task { @MainActor in self?.present(error) }
            },
            onEnded: { [weak self] in
                Task { @MainActor in await self?.playbackEnded() }
            })
        loadPreviewForSelection()
    }

    var fullQualityPreview: Bool {
        get { preferences.fullQualityPreview ?? false }
        set {
            updatePreferences { $0.fullQualityPreview = newValue }
            loadPreviewForSelection()
        }
    }

    func selectionChanged() {
        let selected = selectedEntry?.id
        previewedID = selected
        Task { await analysisGate.prefer(selected) }
        loadPreviewForSelection()
    }

    func loadPreviewForSelection() {
        previewUpdateTask?.cancel()
        previewUpdateTask = Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(60))
            guard !Task.isCancelled else { return }
            await self?.applyPreviewSource()
        }
    }

    private func applyPreviewSource() async {
        guard let preview else { return }
        guard let entry = selectedEntry, let analysis = entry.analysis else {
            await preview.stop()
            previewLoadedURL = nil
            playheadSeconds = 0
            return
        }
        let info = entry.item.settings.applied(to: analysis.info)
        let source = PreviewSource(
            url: entry.url, info: info, colour: analysis.colour,
            manual: entry.item.settings.manualAdjustment, size: outputSettings.size,
            detail: outputSettings.detail, stabilisation: entry.item.settings.stabilisation,
            remaster: entry.item.settings.remaster, fullQuality: fullQualityPreview)
        do {
            if previewLoadedURL == entry.url {
                try await preview.update(source)
            } else {
                isPlaying = false
                try await preview.load(source)
                previewLoadedURL = entry.url
            }
            playheadSeconds = await preview.currentTime.seconds
        } catch {
            previewLoadedURL = nil
            present(error)
        }
    }

    func togglePlayback() {
        guard preview != nil, previewLoadedURL != nil else { return }
        if isPlaying {
            isPlaying = false
            Task {
                await preview?.pause()
                await batch?.setPreview(.paused)
            }
        } else {
            isPlaying = true
            Task {
                await preview?.play()
                await batch?.setPreview(.playing)
            }
            startPlayheadUpdates()
        }
    }

    private func playbackEnded() async {
        guard let preview else { return }
        isPlaying = false
        playheadTask?.cancel()
        playheadSeconds = await preview.currentTime.seconds
        await batch?.setPreview(.paused)
    }

    private func startPlayheadUpdates() {
        playheadTask?.cancel()
        playheadTask = Task { [weak self] in
            while !Task.isCancelled {
                guard let self, self.isPlaying, let preview = self.preview else { return }
                self.playheadSeconds = await preview.currentTime.seconds
                try? await Task.sleep(for: .milliseconds(100))
            }
        }
    }

    func seekPreview(to seconds: Double) {
        guard let preview else { return }
        playheadSeconds = seconds
        let time = Rational(Int64(max(seconds, 0) * 90_000), 90_000)
        Task { try? await preview.seek(to: time) }
    }

    func stepPreview(by frames: Int) {
        guard let preview else { return }
        isPlaying = false
        Task {
            try? await preview.step(by: frames)
            playheadSeconds = await preview.currentTime.seconds
        }
    }

    func showExported(_ frame: RenderedFrame) {
        guard !exportedPreviewBusy, let preview else { return }
        exportedPreviewBusy = true
        Task {
            try? await preview.showExported(frame)
            exportedPreviewBusy = false
        }
    }

    var previewDuration: Double {
        selectedEntry?.duration ?? 0
    }

    var playheadText: String {
        Formatters.duration(playheadSeconds)
    }

    var durationText: String {
        Formatters.duration(previewDuration)
    }

    func adjustDivider(by delta: Double) {
        dividerFraction = min(max(dividerFraction + delta, 0.05), 0.95)
    }
}
