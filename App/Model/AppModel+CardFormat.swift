// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineMedia

enum CardFormatAvailability {
    static let allowsFormatting = false
}

extension AppModel {
    func refreshCardFormatOffer() {
        guard !formatOfferDeclined else {
            cardFormatOffer = nil
            return
        }
        guard let session = cardSession, let card = activeCard,
            card.identity.isSameVolume(as: session.card.identity)
        else {
            cardFormatOffer = nil
            return
        }
        let cardEntries = entries.filter { location(for: $0.id).cardUUID == session.cardUUID }
        let allFinished = !cardEntries.isEmpty && cardEntries.allSatisfy { $0.status.isFinished }
        guard allFinished else {
            cardFormatOffer = nil
            return
        }
        let inspector = FileSystemVolumeInspector()
        let facts = inspector.facts(for: card.volumeURL)
        var blockers: [String] = []
        if facts == nil || !(facts?.isExternal ?? false) {
            blockers.append(String(localized: "The card isn't connected to this Mac."))
        }
        if let facts, let outputFacts = inspector.facts(for: existingAncestor(of: destination)),
            outputFacts.identity.isSameVolume(as: facts.identity)
        {
            blockers.append(
                String(localized: "The output folder is on this drive. Choose another drive for the output first."))
        }
        if session.failedCount > 0 {
            blockers.append(String(localized: "\(session.failedCount) recordings failed to copy."))
        }
        if session.skippedCount > 0 {
            blockers.append(String(localized: "\(session.skippedCount) files were skipped."))
        }
        let recordingsSafe = session.inventory.recordings.filter { file in
            guard let copy = session.verifiedCopy(for: file) else { return false }
            return FileManager.default.fileExists(atPath: copy.copyURL.path)
        }.count
        if recordingsSafe < session.inventory.recordings.count {
            blockers.append(String(localized: "Some originals don't have a verified copy yet."))
        }
        let photosPending = session.inventory.photos.filter { file in
            guard let copy = session.verifiedCopy(for: file) else { return true }
            return !FileManager.default.fileExists(atPath: copy.copyURL.path)
        }.count
        let othersPending = session.inventory.otherFiles.filter { file in
            guard let copy = session.verifiedCopy(for: file) else { return true }
            return !FileManager.default.fileExists(atPath: copy.copyURL.path)
        }.count
        if !session.copiedFirst {
            blockers.append(String(localized: "Copy the originals first, then format."))
        }
        cardFormatOffer = CardFormatOffer(
            cardName: card.identity.name, cardCapacity: facts?.totalCapacity,
            canFormat: blockers.isEmpty && photosPending == 0 && othersPending == 0,
            blockers: blockers, pendingPhotos: photosPending, pendingOtherFiles: othersPending,
            recordingsSafe: recordingsSafe, canEject: !session.copiedFirst)
    }

    func presentCardFormatConfirmation() {
        guard CardFormatAvailability.allowsFormatting else { return }
        refreshCardFormatOffer()
        guard cardFormatOffer?.canFormat == true, let session = cardSession, let card = activeCard else {
            return
        }
        formatConfirmation = CardFormatConfirmation(
            card: card, cardCapacity: cardFormatOffer?.cardCapacity, inventory: session.inventory,
            verifiedCopies: session.verifiedCopies, failedCount: session.failedCount,
            skippedCount: session.skippedCount, format: CardFormat(volumeName: card.identity.name))
    }

    func performCardFormat() {
        guard let confirmation = formatConfirmation else { return }
        formatConfirmation = nil
        Task { [weak self] in
            guard let self else { return }
            do {
                let formatter = CardFormatter(eraser: DiskUtilEraser())
                _ = try await formatter.format(
                    CardFormatRequest(
                        card: confirmation.card,
                        importedCardIdentity: confirmation.card.identity,
                        importedInventory: confirmation.inventory,
                        verifiedCopies: confirmation.verifiedCopies,
                        failedCount: confirmation.failedCount,
                        skippedCount: confirmation.skippedCount,
                        outputFolder: self.destination,
                        format: confirmation.format))
                self.cardBanner = .formatted
                self.cardFormatOffer = nil
                self.cardSession = nil
                CardSessionStore.save(nil)
            } catch {
                self.presentError(
                    TemperlineErrors.message(for: error),
                    title: String(localized: "The card wasn't formatted"))
            }
        }
    }

    func keepCardAsItIs() {
        formatOfferDeclined = true
        cardFormatOffer = nil
    }

    func existingAncestor(of url: URL) -> URL {
        var candidate = url.standardizedFileURL
        while !FileManager.default.fileExists(atPath: candidate.path) {
            let parent = candidate.deletingLastPathComponent()
            if parent.path == candidate.path { return candidate }
            candidate = parent
        }
        return candidate
    }
}
