// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import Foundation
import TemperlineMedia

extension AppModel {
    func startCardWatching() {
        guard cardWatcher == nil else { return }
        let watcher = CardWatcher()
        watcher.onMount = { [weak self] url in self?.volumeMounted(url) }
        watcher.onUnmount = { [weak self] url in self?.volumeUnmounted(url) }
        watcher.start()
        cardWatcher = watcher
        scanConnectedCards()
    }

    var cardDetectionScope: CardDetectionScope {
        preferences.cardDetection ?? .handycam
    }

    func setCardDetectionScope(_ scope: CardDetectionScope) {
        updatePreferences { $0.cardDetection = scope }
        scanConnectedCards()
    }

    private func scanConnectedCards() {
        Task { [weak self] in
            guard let self else { return }
            let detector = self.cardDetector()
            let volumes = detector.connectedVolumes()
            let cards = await Task.detached(priority: .utility) { detector.detect(in: volumes) }.value
            for card in cards {
                self.cardFound(card)
            }
        }
    }

    func cardDetector(scope: CardDetectionScope? = nil) -> CardDetector {
        CardDetector(scope: scope ?? cardDetectionScope) { url in
            guard let info = try? ClipInfo.read(url) else { return false }
            return Raster.supported.contains(info.raster)
        }
    }

    private func mountedCard(at url: URL) async -> Card? {
        let preferred = cardDetector()
        let widest = cardDetector(scope: .anyCard)
        if let card = await Task.detached(priority: .utility, operation: { preferred.detect(at: url) }).value {
            return card
        }
        guard entries.contains(where: { $0.status.isPausedForCardRemoval }) else { return nil }
        let card = await Task.detached(priority: .utility) { widest.detect(at: url) }.value
        return card.flatMap { hasPausedCardWork($0) ? $0 : nil }
    }

    func volumeMounted(_ url: URL) {
        Task { [weak self] in
            guard let self else { return }
            guard let card = await self.mountedCard(at: url) else {
                self.resumePausedOutput()
                return
            }
            if let active = self.activeCard, active.identity.isSameVolume(as: card.identity),
                self.cardMissing
            {
                self.activeCard = card
                self.cardMissing = false
                self.cardBanner = .converting(cardName: card.identity.name)
                self.resumeCardConversion()
                self.resumeCardCopy()
            } else if self.hasPausedCardWork(card) {
                self.activeCard = card
                self.cardMissing = false
                self.cardBanner = .converting(cardName: card.identity.name)
                self.resumeCardConversion()
                self.resumeCardCopy()
            } else if self.activeCard?.identity.uuid != card.identity.uuid {
                self.cardFound(card)
            }
            self.resumePausedOutput()
        }
    }

    private func hasPausedCardWork(_ card: Card) -> Bool {
        entries.contains { entry in
            entry.status.isPausedForCardRemoval && location(for: entry.id).cardUUID == card.identity.uuid
        }
    }

    func volumeUnmounted(_ url: URL) {
        let path = url.standardizedFileURL.path
        if let card = activeCard, card.volumeURL.standardizedFileURL.path == path {
            cardMissing = true
            pauseReadFailures(on: card.volumeURL)
            if cardCopyTask != nil || cardCopySuspended {
                cardBanner = .cardMissing(cardName: card.identity.name)
            }
            if entries.contains(where: { $0.isActive }) || isConverting {
                cardBanner = .cardMissing(cardName: card.identity.name)
                suspendForCardRemoval()
            }
            return
        }
        let destinationPath = destination.standardizedFileURL.path
        if destinationPath == path || destinationPath.hasPrefix(path + "/") {
            outputMissing = true
            if isConverting { suspendForOutputRemoval() }
        }
    }

    func cardFound(_ card: Card) {
        guard !cardSheetShown, !cardSheet.scanning else { return }
        if let active = activeCard, active.identity.isSameVolume(as: card.identity), !cardMissing {
            return
        }
        if hasPausedCardWork(card), !isConverting {
            activeCard = card
            cardMissing = false
            cardBanner = .converting(cardName: card.identity.name)
            resumeCardConversion()
            resumeCardCopy()
            return
        }
        activeCard = card
        cardMissing = false
        let optionHeld = NSEvent.modifierFlags.contains(.option)
        let skipSheet = preferences.rememberCardOption && !preferences.askOnCardInsert && !optionHeld
        presentCardSheet(card, autoImport: skipSheet)
    }

    func presentCardSheet(_ card: Card, autoImport: Bool) {
        let location =
            preferences.cardLocationPath.map { URL(fileURLWithPath: $0) } ?? destination
        cardSheet = CardSheetState(
            card: card, location: location, copyFirst: preferences.cardCopyFirst)
        cardSheetShown = !autoImport
        Task { [weak self] in
            guard let self else { return }
            await self.scanCardSheet()
            guard autoImport else { return }
            if self.cardSheetCanContinue, self.cardSheet.newRecordings > 0,
                !self.preferences.askOnCardInsert
            {
                self.beginCardImport()
            } else {
                self.cardSheetShown = true
            }
        }
    }

    func scanCardSheet() async {
        guard let card = cardSheet.card else { return }
        let scan = UUID()
        cardSheet.scan = scan
        cardSheet.scanning = true
        cardSheet.recordingsRead = 0
        cardSheet.recordingsToRead = 0
        let ledger = (try? ImportLedger.load(from: AppPaths.ledger)) ?? ImportLedger()
        let found = await Task.detached(priority: .userInitiated) {
            try? CardInventoryScanner().scan(card: card)
        }.value
        guard cardSheet.scan == scan else { return }
        cardSheet.recordingsToRead = found?.recordings.count ?? 0
        var result: (CardInventory, Double)?
        if let found {
            let duration = await found.recordingSeconds { [weak self] done in
                await self?.cardRecordingsRead(done, scan: scan)
            }
            result = (found, duration)
        }
        guard !Task.isCancelled, cardSheet.scan == scan else { return }
        guard let (inventory, duration) = result else {
            cardSheet.scanning = false
            cardSheet.scanFailed = true
            return
        }
        cardSheet.inventory = inventory
        cardSheet.totalDuration = duration
        cardSheet.spaceNeeded = inventory.recordings.reduce(0) { $0 + $1.size }
        cardSheet.availableSpace = cardSheet.location.flatMap { DiskSpace.available(at: $0) }
        cardSheet.newRecordings = ledger.newFiles(from: inventory.recordings, on: card.identity).count
        cardSheet.alreadyImported = inventory.recordings.count - cardSheet.newRecordings
        if cardSheet.name.isEmpty {
            cardSheet.name = ImportName.suggest(for: inventory.recordings)
        }
        if cardSheet.copyFirst, !cardSheetHasEnoughSpace {
            cardSheet.copyFirst = false
            cardSheet.spaceWarning = String(
                localized: "There isn't enough space to copy first, so the card will be read directly.")
        }
        cardSheet.scanning = false
        cardSheet.nameReady = true
    }

    private func cardRecordingsRead(_ count: Int, scan: UUID) {
        guard cardSheet.scan == scan else { return }
        cardSheet.recordingsRead = count
    }

    var cardSheetProgressText: String {
        String(
            format: String(localized: "Reading recording %lld of %lld…"),
            Int64(cardSheet.recordingsRead), Int64(cardSheet.recordingsToRead))
    }

    var cardSheetHasEnoughSpace: Bool {
        guard let available = cardSheet.availableSpace else { return true }
        return cardSheet.spaceNeeded <= available
    }

    var cardSheetCanContinue: Bool {
        !cardSheet.scanning && !cardSheet.scanFailed
            && (cardSheet.inventory?.recordings.isEmpty == false)
            && !(cardSheet.copyFirst && !cardSheetHasEnoughSpace)
    }

    var cardSheetSummaryText: String {
        guard let inventory = cardSheet.inventory else {
            return String(localized: "Reading the card…")
        }
        let count = inventory.recordings.count
        let clips =
            count == 1
            ? String(localized: "1 recording")
            : String(localized: "\(count) recordings")
        let duration = Formatters.duration(cardSheet.totalDuration)
        if let range = cardSheetDateRange {
            return String(format: String(localized: "%@ · %@ · %@"), clips, duration, range)
        }
        return String(format: String(localized: "%@ · %@"), clips, duration)
    }

    var cardSheetDateRange: String? {
        let dates = (cardSheet.inventory?.recordings ?? []).compactMap(\.modified).sorted()
        guard let first = dates.first, let last = dates.last else { return nil }
        let formatter = DateFormatter()
        formatter.locale = .current
        formatter.dateStyle = .medium
        formatter.timeStyle = .none
        if first == last { return formatter.string(from: first) }
        return String(
            format: String(localized: "%@ to %@"), formatter.string(from: first),
            formatter.string(from: last))
    }

    var cardSheetNewSummary: String? {
        guard !cardSheet.scanning, cardSheet.inventory != nil else { return nil }
        let new =
            cardSheet.newRecordings == 1
            ? String(localized: "1 new recording")
            : String(localized: "\(cardSheet.newRecordings) new recordings")
        if cardSheet.alreadyImported == 0 {
            return new
        }
        let old =
            cardSheet.alreadyImported == 1
            ? String(localized: "1 already imported")
            : String(localized: "\(cardSheet.alreadyImported) already imported")
        return String(format: String(localized: "%@, %@"), new, old)
    }

    func beginCardImport() {
        guard let card = activeCard, let inventory = cardSheet.inventory else { return }
        let trimmed = cardSheet.name.trimmingCharacters(in: .whitespacesAndNewlines)
        let name = trimmed.isEmpty ? ImportName.suggest(for: inventory.recordings) : trimmed
        let location = cardSheet.location ?? destination
        let root = location.appendingPathComponent(name, isDirectory: true)
        let copyFirst = cardSheet.copyFirst
        let remember = cardSheet.remember
        updatePreferences { preferences in
            preferences.cardCopyFirst = copyFirst
            preferences.cardLocationPath = location.path
            if remember { preferences.rememberCardOption = true }
        }
        cardSheetShown = false
        formatOfferDeclined = false
        var session = CardSession(
            card: card, inventory: inventory, verifiedCopies: [], copiedFirst: copyFirst,
            outputRoot: root)
        if let existing = cardSession, existing.cardUUID == card.identity.uuid,
            existing.outputRoot == root
        {
            session.verifiedCopies = existing.verifiedCopies
        }
        cardSession = session
        CardSessionStore.save(session)
        if copyFirst {
            startCardCopy(card: card, inventory: inventory, session: session)
        } else {
            addDirectCardItems(card: card, inventory: inventory, session: session)
        }
    }
}
