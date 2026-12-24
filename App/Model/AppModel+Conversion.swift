// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import Foundation
import TemperlineMedia

extension AppModel {
    func convert(_ ids: [UUID]) {
        let chosen = Set(ids)
        let items = entries.filter { chosen.contains($0.id) && ($0.isConvertible || $0.isRepeatable) }
        guard !isConverting, !items.isEmpty else { return }
        if preferences.destinationPath == nil {
            confirmFirstDestination()
            guard preferences.destinationPath != nil else { return }
        }
        do {
            try FileManager.default.createDirectory(at: destination, withIntermediateDirectories: true)
            try DiskSpace.require(estimatedBytes(of: items), at: destination)
        } catch {
            present(error)
            return
        }
        items.filter(\.isRepeatable).forEach { retry($0.id) }
        readFailedIDs.subtract(items.map(\.id))
        isConverting = true
        finishedInRun = 0
        notificationSent = false
        outputMissing = false
        cardSuspend = false
        runItemIDs = Set(items.map(\.id))
        if sleepPreventer == nil { sleepPreventer = SleepPreventer() }
        sleepPreventer?.start(reason: "Converting video")
        NotificationService.requestAuthorization()
        let direct = items.filter { isDirectCardItem($0.id) && !cardRunning.contains($0.id) }
        let others = items.filter { !isDirectCardItem($0.id) }
        directBacklog = direct.map(\.id)
        if !others.isEmpty { enqueue(others) }
        pumpDirectBacklog()
    }

    func enqueue(_ items: [QueueEntry]) {
        guard !items.isEmpty else { return }
        if batch == nil {
            batch = BatchConverter { [weak self] event in
                Task { @MainActor in self?.handle(event) }
            }
        }
        let requests = items.compactMap { entry -> BatchItem? in
            let location = location(for: entry.id)
            let base = location.outputBase ?? destination
            let output = base.appendingPathComponent(location.relativeDirectory, isDirectory: true)
            let request = ConversionRequest(
                sources: entry.item.allSources, outputDirectory: output, settings: outputSettings,
                clip: entry.item.settings, analysis: entry.analysis)
            return BatchItem(id: entry.id, request: request)
        }
        runItemIDs.formUnion(items.map(\.id))
        Task { await batch?.enqueue(requests) }
    }

    func handle(_ event: BatchEvent) {
        switch event {
        case .started(let id):
            handleStarted(id)
        case .progress(let id, let progress, let framesPerSecond):
            handleProgress(id, progress, framesPerSecond)
        case .paused(let id, let reason):
            handlePaused(id, reason)
        case .resumed(let id):
            handleResumed(id)
        case .finished(let id, let result):
            handleFinished(id, result)
        case .failed(let id, let error):
            handleFailed(id, error)
        case .cancelled(let id):
            handleCancelled(id)
        case .governor(let decision, let running, let framesPerSecond):
            governorNote = decision.reason
            runningCount = running
            self.framesPerSecond = framesPerSecond
        case .drained:
            pumpDirectBacklog()
            if directBacklog.isEmpty && cardRunning.isEmpty {
                finishConversion()
            }
        }
    }

    private func handleStarted(_ id: UUID) {
        runningCount += 1
        if isCardItem(id) { cardRunning.insert(id) }
        updateEntry(id) { entry in
            entry.item.status = .running
            entry.pauseReason = nil
            entry.pauseDetail = nil
        }
    }

    private func handleProgress(_ id: UUID, _ progress: ConversionProgress, _ rate: Double) {
        framesPerSecond = rate
        updateEntry(id) { entry in
            entry.progress = progress.fraction
            entry.rate = rate
        }
        if let frame = progress.preview, selectedEntry?.id == id, !isPlaying {
            showExported(frame)
        }
        updateTotalFraction()
    }

    private func handlePaused(_ id: UUID, _ reason: GovernorReason) {
        runningCount = max(runningCount - 1, 0)
        governorNote = reason
        let pause = pauseReason(for: reason)
        let detail = reason == .diskFull ? diskFullDetail(for: id) : nil
        updateEntry(id) { entry in
            entry.item.status = .paused(pause)
            entry.pauseReason = pause
            entry.pauseDetail = detail
        }
    }

    private func diskFullDetail(for id: UUID) -> String {
        let base = location(for: id).outputBase ?? destination
        let volume = VolumeIdentity(volumeURL: base)?.name ?? base.lastPathComponent
        let available = DiskSpace.available(at: base) ?? 0
        let needed = Int64((entry(id)?.outputDuration ?? 0) * estimatedVideoBitrate / 8)
        let freeUp = max(needed - available, 0)
        return String(
            format: String(localized: "There isn't enough space on %@. Free up %@, then resume."),
            volume, Formatters.bytes(freeUp))
    }

    private func handleResumed(_ id: UUID) {
        runningCount += 1
        updateEntry(id) { entry in
            entry.item.status = .running
            entry.pauseReason = nil
            entry.pauseDetail = nil
        }
    }

    private func handleFinished(_ id: UUID, _ result: ConversionResult) {
        complete(id)
        finishedInRun += 1
        updateEntry(id) { entry in
            entry.item.status = .finished(
                FinishedOutput(
                    url: result.output, finishedAt: Date(), repairedDamage: result.repairedDamage))
            entry.progress = 1
            entry.pauseReason = nil
            entry.pauseDetail = nil
        }
        recordDirectImport(id)
        if selectedEntry?.id == id { loadPreviewForSelection() }
        saveQueueNow()
        refreshCardFormatOffer()
    }

    private func handleFailed(_ id: UUID, _ error: Error) {
        complete(id)
        if isDirectCardItem(id) {
            if cardMissing {
                pauseForCardRemoval(id)
                return
            }
            if SourceLoss.isReadFailure(error) {
                readFailedIDs.insert(id)
                if let card = activeCard, let url = entry(id)?.url,
                    SourceLoss.isInside(url, volume: card.volumeURL), SourceLoss.isGone(url, volume: card.volumeURL)
                {
                    volumeUnmounted(card.volumeURL)
                    return
                }
            }
        }
        let message = TemperlineErrors.message(for: error)
        updateEntry(id) { entry in
            entry.item.status = .failed(message)
            entry.pauseReason = nil
            entry.pauseDetail = nil
        }
        recordIssue("conversion \(String(describing: type(of: error)))")
        saveQueueNow()
        checkOutputReachability(failed: id)
    }

    func pauseReadFailures(on volume: URL) {
        let lost = entries.filter { readFailedIDs.contains($0.id) && SourceLoss.isInside($0.url, volume: volume) }
        for entry in lost {
            readFailedIDs.remove(entry.id)
            pauseForCardRemoval(entry.id)
        }
    }

    private func pauseForCardRemoval(_ id: UUID) {
        updateEntry(id) { entry in
            entry.item.status = .paused(.cardRemoved)
            entry.pauseReason = .cardRemoved
        }
    }

    private func handleCancelled(_ id: UUID) {
        complete(id)
        updateEntry(id) { entry in
            if case .paused = entry.status { return }
            entry.item.status = .pending
            entry.progress = nil
        }
    }

    private func complete(_ id: UUID) {
        runningCount = max(runningCount - 1, 0)
        if cardRunning.remove(id) != nil {
            pumpDirectBacklog()
        }
    }

    private func updateEntry(_ id: UUID, _ change: (inout QueueEntry) -> Void) {
        guard let index = index(of: id) else { return }
        change(&entries[index])
    }

    func pauseReason(for reason: GovernorReason) -> PauseReason {
        switch reason {
        case .thermalHold, .thermalSerious, .thermalCritical: return .thermal
        case .memoryWarning, .memoryCritical: return .memoryPressure
        case .lowPower: return .lowPower
        case .previewDropping: return .previewPriority
        case .diskFull: return .diskFull
        default: return .governor
        }
    }

    func finishConversion() {
        guard isConverting else { return }
        isConverting = false
        runningCount = 0
        cardRunning.removeAll()
        sleepPreventer?.stop()
        if !cardSuspend, !outputMissing, !notificationSent, finishedInRun > 0, !NSApp.isActive {
            notificationSent = true
            NotificationService.postQueueFinished(count: finishedInRun)
        }
        updateTotalFraction()
        refreshCardFormatOffer()
    }

    func stopConversion() {
        guard isConverting else { return }
        directBacklog.removeAll()
        Task {
            await batch?.stop()
            finishConversion()
        }
    }

    func stopConversionForQuit() async {
        await batch?.stop()
        finishConversion()
        saveQueueNow()
    }

    func updateTotalFraction() {
        let relevant = entries.filter { runItemIDs.contains($0.id) }
        guard !relevant.isEmpty else {
            totalFraction = 0
            return
        }
        let total = relevant.reduce(0.0) { partial, entry in
            if entry.status.isFinished { return partial + 1 }
            return partial + (entry.progress ?? 0)
        }
        totalFraction = total / Double(relevant.count)
    }

    func checkOutputReachability(failed id: UUID) {
        let location = location(for: id)
        let base = location.outputBase ?? destination
        guard !OutputLocation.isReachable(base) else { return }
        outputMissing = true
        cardSuspend = true
        Task {
            await batch?.stop()
            for index in entries.indices where entries[index].isActive {
                entries[index].item.status = .paused(.outputUnavailable)
                entries[index].pauseReason = .outputUnavailable
            }
            finishConversion()
            cardBanner = .outputMissing
        }
    }

    func resumePausedOutput() {
        guard !isConverting else { return }
        let ids = Set(
            entries.filter { entry in
                guard case .paused(.outputUnavailable) = entry.status else { return false }
                return canResume(entry)
            }.map(\.id))
        guard !ids.isEmpty else { return }
        outputMissing = false
        cardSuspend = false
        if cardBanner == .outputMissing { cardBanner = nil }
        for index in entries.indices where ids.contains(entries[index].id) {
            entries[index].item.status = .pending
        }
        resumeConversion(for: ids)
    }

    private func canResume(_ entry: QueueEntry) -> Bool {
        let base = location(for: entry.id).outputBase ?? destination
        guard OutputLocation.isReachable(base) else { return false }
        return FileManager.default.fileExists(atPath: entry.url.path)
    }

    func resumeConversion(for ids: Set<UUID>) {
        guard !isConverting, !ids.isEmpty else { return }
        isConverting = true
        finishedInRun = 0
        notificationSent = false
        cardSuspend = false
        outputMissing = false
        if sleepPreventer == nil { sleepPreventer = SleepPreventer() }
        sleepPreventer?.start(reason: "Converting video")
        let direct = ids.filter { isDirectCardItem($0) }
        let others = ids.subtracting(direct)
        directBacklog = ordered(Set(directBacklog).union(direct))
        if !others.isEmpty {
            enqueue(entries.filter { others.contains($0.id) })
        }
        pumpDirectBacklog()
    }

    func confirmQuitDuringWork() -> Bool {
        let alert = NSAlert()
        alert.messageText = String(localized: "Quit Temperline?")
        if cardCopyTask != nil && !isConverting {
            alert.informativeText = String(
                localized:
                    "A card copy is running. Quitting stops it, and the unfinished copy is deleted."
            )
        } else {
            alert.informativeText = String(
                localized:
                    "A conversion is running. Quitting stops it, and the unfinished output is deleted."
            )
        }
        alert.alertStyle = .warning
        alert.addButton(withTitle: String(localized: "Quit"))
        let keep = cardCopyTask != nil && !isConverting
            ? String(localized: "Keep Copying")
            : String(localized: "Keep Converting")
        alert.addButton(withTitle: keep)
        return alert.runModal() == .alertFirstButtonReturn
    }
}
