// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import Foundation
import TemperlineMedia
import TemperlineMPEG

extension AppModel {
    func beginAnalysis(of id: UUID) {
        guard analysisTasks[id] == nil, let entry = entry(id) else { return }
        guard let index = index(of: id) else { return }
        entries[index].analysisPhase = .running
        let url = entry.url
        let parts = entry.item.parts
        analysisTasks[id] = Task { [weak self] in
            guard let self else { return }
            var analysis: ClipAnalysis?
            var failure: Error?
            do {
                analysis = try await self.cachedOrFreshAnalysis(of: url, id: id)
            } catch {
                failure = error
            }
            var extra = 0.0
            if analysis != nil, !parts.isEmpty {
                extra = await Task.detached(priority: .utility) { () -> Double in
                    parts.reduce(0.0) { total, part in
                        total + ((try? MediaFile(url: part))?.info.duration.seconds ?? 0)
                    }
                }.value
            }
            guard !Task.isCancelled else { return }
            self.finishAnalysis(id: id, analysis: analysis, failure: failure, partDuration: extra)
        }
        generateThumbnail(for: id, url: url)
    }

    private func cachedOrFreshAnalysis(of url: URL, id: UUID) async throws -> ClipAnalysis {
        if let cached = await clipCache.analysis(for: url) { return cached }
        await analysisGate.acquire(for: id)
        do {
            let analysis = try await AnalysisHelper.analyse(url)
            await analysisGate.release()
            await remember(analysis, of: url)
            return analysis
        } catch {
            await analysisGate.release()
            throw error
        }
    }

    private func remember(_ analysis: ClipAnalysis, of url: URL) async {
        do {
            try await clipCache.remember(analysis, for: url)
        } catch {
            recordIssue("cache \(String(describing: type(of: error)))")
        }
    }

    private func generateThumbnail(for id: UUID, url: URL) {
        let cache = clipCache
        Task { [weak self] in
            guard let data = await cache.thumbnail(for: url) else { return }
            guard !Task.isCancelled, let self else { return }
            guard let index = self.index(of: id), let image = NSImage(data: data) else { return }
            self.entries[index].thumbnail = image
        }
    }

    private func finishAnalysis(id: UUID, analysis: ClipAnalysis?, failure: Error?, partDuration: Double) {
        analysisTasks[id] = nil
        guard let index = index(of: id) else { return }
        if let analysis {
            entries[index].analysis = analysis
            entries[index].partDuration = partDuration
            entries[index].analysisPhase = .ready
        } else if let failure {
            if failure is CancellationError {
                entries[index].analysisPhase = .waiting
                return
            }
            let message = TemperlineErrors.message(for: failure)
            entries[index].analysisPhase = .failed(message)
            if entries[index].status == .pending {
                entries[index].item.status = .failed(message)
            }
            recordIssue("analysis \(String(describing: type(of: failure)))")
        }
        if selectedEntry?.id == id {
            loadPreviewForSelection()
        }
        scheduleQueueSave()
    }

    func recordIssue(_ category: String) {
        recentIssues.append(category)
        if recentIssues.count > 20 {
            recentIssues.removeFirst(recentIssues.count - 20)
        }
    }
}
