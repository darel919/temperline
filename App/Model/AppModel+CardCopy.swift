// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import Foundation
import TemperlineMedia
import TemperlineMPEG

extension AppModel {
    func startCardCopy(card: Card, inventory: CardInventory, session: CardSession) {
        let ledger = (try? ImportLedger.load(from: AppPaths.ledger)) ?? ImportLedger()
        let newRecordings = ledger.newFiles(from: inventory.recordings, on: card.identity)
        dropFailedRows(for: newRecordings)
        guard !newRecordings.isEmpty else {
            cardCopySuspended = false
            if inventory.recordings.allSatisfy({ hasVerifiedCopy($0, in: session) }) {
                cardBanner = .copied
            }
            refreshCardFormatOffer()
            return
        }
        cardCopySuspended = false
        cardBanner = .copying(
            copied: 0, total: newRecordings.count,
            target: Formatters.relativePath(session.outputRoot))
        cardCopyTask?.cancel()
        cardCopyTask = Task { [weak self] in
            guard let self else { return }
            await self.copyCardRecordings(card: card, recordings: newRecordings, session: session)
            if !Task.isCancelled { self.cardCopyTask = nil }
        }
    }

    private func dropFailedRows(for files: [CardInventory.File]) {
        let paths = Set(files.map { $0.url.standardizedFileURL.path })
        let ids = Set(
            entries.filter { entry in
                guard case .failed = entry.status else { return false }
                return entry.item.allSources.contains { paths.contains($0.standardizedFileURL.path) }
            }.map(\.id))
        if !ids.isEmpty { removeEntries(ids) }
    }

    private enum CardCopyOutcome {
        case finished
        case stopped
        case space(String)
    }

    private func copyCardRecordings(
        card: Card, recordings: [CardInventory.File], session: CardSession
    ) async {
        let originals = session.outputRoot.appendingPathComponent("Originals", isDirectory: true)
        let converted = session.outputRoot.appendingPathComponent("Converted", isDirectory: true)
        var ledger = (try? ImportLedger.load(from: AppPaths.ledger)) ?? ImportLedger()
        let importer = CardImporter()
        var copiedCount = 0
        var current = cardSession ?? session
        for group in recordingGroups(recordings) {
            if Task.isCancelled { break }
            let outcome = await copyGroup(
                group, card: card, originals: originals, converted: converted, importer: importer,
                ledger: &ledger, current: &current, copiedCount: &copiedCount,
                total: recordings.count, target: session.outputRoot)
            cardSession = current
            CardSessionStore.save(current)
            saveLedger(ledger)
            if case .space(let message) = outcome {
                suspendCardCopy(message: message)
                return
            }
            if case .stopped = outcome { break }
        }
        guard !Task.isCancelled else { return }
        finishCardCopy(recordings: recordings, session: current)
    }

    private func copyGroup(
        _ group: [CardInventory.File], card: Card, originals: URL, converted: URL,
        importer: CardImporter, ledger: inout ImportLedger, current: inout CardSession,
        copiedCount: inout Int, total: Int, target: URL
    ) async -> CardCopyOutcome {
        var copies: [CopiedFile] = []
        var outcome = CardCopyOutcome.finished
        for file in group {
            if Task.isCancelled {
                outcome = .stopped
                break
            }
            let result = await copyOne(file, card: card, originals: originals, importer: importer)
            switch result {
            case .success(let summary) where summary.interrupted:
                outcome = .stopped
            case .success(let summary):
                if let copy = summary.copied.first {
                    copies.append(copy)
                    recordCopy(
                        copy, file: file, card: card, ledger: &ledger, current: &current,
                        copiedCount: &copiedCount, total: total, target: target)
                } else if let failure = summary.failed.first {
                    addCardFailure(
                        file, message: failure.reason, card: card, outputRoot: converted)
                }
            case .failure(let error):
                outcome = failureOutcome(
                    error, file: file, card: card, outputRoot: converted)
            }
            if case .finished = outcome { continue }
            break
        }
        if !copies.isEmpty {
            addCardEntry(
                sources: copies.map(\.destination), cardUUID: card.identity.uuid,
                outputRoot: converted, direct: false)
        }
        return outcome
    }

    private func recordCopy(
        _ copy: CopiedFile, file: CardInventory.File, card: Card, ledger: inout ImportLedger,
        current: inout CardSession, copiedCount: inout Int, total: Int, target: URL
    ) {
        copiedCount += 1
        current.record([
            VerifiedCardCopy(
                cardUUID: card.identity.uuid, relativePath: relativePath(of: copy.source, on: card),
                size: copy.size, copyURL: copy.destination, sha256: copy.sha256)
        ])
        ledger.record(file, on: card.identity)
        cardBanner = .copying(
            copied: copiedCount, total: total, target: Formatters.relativePath(target))
    }

    private func failureOutcome(
        _ error: Error, file: CardInventory.File, card: Card, outputRoot: URL
    ) -> CardCopyOutcome {
        if isCardRemoval(error) { return .stopped }
        if case .notEnoughSpace = error as? CardImportError {
            return .space(TemperlineErrors.message(for: error))
        }
        addCardFailure(
            file, message: TemperlineErrors.message(for: error), card: card,
            outputRoot: outputRoot)
        return .finished
    }

    private func finishCardCopy(recordings: [CardInventory.File], session: CardSession) {
        if recordings.allSatisfy({ hasVerifiedCopy($0, in: session) }) {
            cardCopySuspended = false
            cardBanner = .copied
        } else {
            suspendCardCopy(message: nil)
        }
        refreshCardFormatOffer()
    }

    private func hasVerifiedCopy(_ file: CardInventory.File, in session: CardSession) -> Bool {
        guard let copy = session.verifiedCopy(for: file) else { return false }
        return FileManager.default.fileExists(atPath: copy.copyURL.path)
    }

    private func suspendCardCopy(message: String?) {
        cardCopySuspended = true
        if let message {
            cardBanner = .failed(message)
        } else if let card = activeCard,
            FileManager.default.fileExists(atPath: card.volumeURL.path)
        {
            cardBanner = .failed(String(localized: "Some recordings couldn't be copied."))
        } else {
            cardMissing = true
            cardBanner = .cardMissing(cardName: activeCard?.identity.name ?? "")
        }
    }

    func resumeCardCopy() {
        guard cardCopySuspended, cardCopyTask == nil, let card = activeCard,
            let session = cardSession, session.card.identity.isSameVolume(as: card.identity)
        else { return }
        cardCopySuspended = false
        startCardCopy(card: card, inventory: session.inventory, session: session)
    }

    private func isCardRemoval(_ error: Error) -> Bool {
        if let importError = error as? CardImportError, importError == .cardRemoved {
            return true
        }
        if let copyError = error as? CardCopyError, case .sourceUnavailable = copyError {
            return true
        }
        guard let card = activeCard else { return false }
        return !FileManager.default.fileExists(atPath: card.volumeURL.path)
    }

    private func copyOne(
        _ file: CardInventory.File, card: Card, originals: URL, importer: CardImporter
    ) async -> Result<CardImportSummary, Error> {
        await Task.detached(priority: .userInitiated) { () -> Result<CardImportSummary, Error> in
            do {
                return .success(try importer.copy([file], from: card, to: originals))
            } catch {
                return .failure(error)
            }
        }.value
    }

    func addDirectCardItems(card: Card, inventory: CardInventory, session: CardSession) {
        let converted = session.outputRoot.appendingPathComponent("Converted", isDirectory: true)
        let ledger = (try? ImportLedger.load(from: AppPaths.ledger)) ?? ImportLedger()
        let queued = Set(entries.flatMap { $0.item.allSources.map { $0.standardizedFileURL.path } })
        let newRecordings = ledger.newFiles(from: inventory.recordings, on: card.identity)
            .filter { !queued.contains($0.url.standardizedFileURL.path) }
        for group in recordingGroups(newRecordings) {
            if let id = addCardEntry(
                sources: group.map(\.url), cardUUID: card.identity.uuid, outputRoot: converted,
                direct: true)
            {
                if !directBacklog.contains(id) { directBacklog.append(id) }
            }
        }
        cardBanner = .converting(cardName: card.identity.name)
    }

    @discardableResult
    func addCardEntry(
        sources: [URL], cardUUID: String, outputRoot: URL, direct: Bool
    ) -> UUID? {
        guard let first = sources.first else { return nil }
        let item = QueueItem(source: first, parts: Array(sources.dropFirst()))
        entries.append(QueueEntry(item: item))
        setLocation(
            EntryLocation(
                relativeDirectory: "", outputBasePath: outputRoot.path, cardUUID: cardUUID,
                directFromCard: direct), for: item.id)
        beginAnalysis(of: item.id)
        scheduleQueueSave()
        return item.id
    }

    func addCardFailure(
        _ file: CardInventory.File, message: String?, card: Card, outputRoot: URL
    ) {
        var item = QueueItem(source: file.url)
        item.status = .failed(message ?? String(localized: "Couldn't be copied"))
        entries.append(QueueEntry(item: item))
        setLocation(
            EntryLocation(
                relativeDirectory: "", outputBasePath: outputRoot.path, cardUUID: card.identity.uuid),
            for: item.id)
    }

    func recordingGroups(_ files: [CardInventory.File]) -> [[CardInventory.File]] {
        let byDirectory = Dictionary(grouping: files) { $0.url.deletingLastPathComponent().path }
        var groups: [[CardInventory.File]] = []
        for key in byDirectory.keys.sorted() {
            let directoryFiles = byDirectory[key] ?? []
            let parts = directoryFiles.map { file in
                RecordingPart(
                    url: file.url, size: file.size, modified: file.modified,
                    formatSignature: file.url.pathExtension.lowercased())
            }
            for group in SplitRecording.group(parts) {
                let urls = Set(group.parts.map(\.url))
                groups.append(directoryFiles.filter { urls.contains($0.url) })
            }
        }
        return groups
    }

    func relativePath(of url: URL, on card: Card) -> String {
        let root = card.volumeURL.standardizedFileURL.path
        let path = url.standardizedFileURL.path
        guard path.hasPrefix(root) else { return url.lastPathComponent }
        return String(path.dropFirst(root.count)).trimmingCharacters(
            in: CharacterSet(charactersIn: "/"))
    }

    func isCardItem(_ id: UUID) -> Bool {
        location(for: id).cardUUID != nil
    }

    func isDirectCardItem(_ id: UUID) -> Bool {
        location(for: id).directFromCard
    }

    func ejectCard() {
        guard let card = activeCard else { return }
        do {
            try NSWorkspace.shared.unmountAndEjectDevice(at: card.volumeURL)
        } catch {
            present(error)
            return
        }
        activeCard = nil
        cardBanner = nil
    }

    func reopenCardSheet() {
        guard let card = activeCard else { return }
        cardCopyTask?.cancel()
        cardCopyTask = nil
        presentCardSheet(card, autoImport: false)
    }

    func stopCardWork() {
        cardCopyTask?.cancel()
        cardCopyTask = nil
        cardCopySuspended = false
        cardBanner = nil
        CardSessionStore.save(cardSession)
    }

    func stopCardWorkForQuit() async {
        guard let task = cardCopyTask else { return }
        task.cancel()
        await task.value
        cardCopyTask = nil
        cardBanner = nil
        CardSessionStore.save(cardSession)
        saveQueueNow()
    }

    func copyCardPhotos() {
        guard let session = cardSession, let card = activeCard else { return }
        let originals = session.outputRoot.appendingPathComponent("Originals", isDirectory: true)
        let extras = session.inventory.photos + session.inventory.otherFiles
        guard !extras.isEmpty else { return }
        Task { [weak self] in
            guard let self else { return }
            let importer = CardImporter()
            var copies: [VerifiedCardCopy] = []
            for file in extras {
                let summary = await Task.detached(priority: .userInitiated) { () -> CardImportSummary? in
                    try? importer.copy([file], from: card, to: originals)
                }.value
                if let copy = summary?.copied.first {
                    copies.append(
                        VerifiedCardCopy(
                            cardUUID: card.identity.uuid,
                            relativePath: self.relativePath(of: copy.source, on: card),
                            size: copy.size, copyURL: copy.destination, sha256: copy.sha256))
                }
            }
            self.cardSession?.record(copies)
            CardSessionStore.save(self.cardSession)
            self.refreshCardFormatOffer()
        }
    }

    func saveLedger(_ ledger: ImportLedger) {
        do {
            try ledger.save(to: AppPaths.ledger)
        } catch {
            presentError(error.localizedDescription)
        }
    }

    func recordDirectImport(_ id: UUID) {
        guard isDirectCardItem(id), let entry = entry(id) else { return }
        let identity = VolumeIdentity(
            uuid: location(for: id).cardUUID ?? "",
            name: cardSession?.card.identity.name ?? activeCard?.identity.name ?? "")
        var ledger = (try? ImportLedger.load(from: AppPaths.ledger)) ?? ImportLedger()
        for url in entry.item.allSources {
            guard let file = ledgerFile(for: url) else { continue }
            ledger.record(file, on: identity)
        }
        saveLedger(ledger)
    }

    private func ledgerFile(for url: URL) -> CardInventory.File? {
        guard
            let values = try? url.resourceValues(
                forKeys: [.fileSizeKey, .contentModificationDateKey])
        else { return nil }
        return CardInventory.File(
            url: url, relativePath: url.lastPathComponent, size: Int64(values.fileSize ?? 0),
            modified: values.contentModificationDate)
    }
}
