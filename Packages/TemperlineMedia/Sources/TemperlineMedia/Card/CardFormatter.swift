// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public struct CardFormatter: Sendable {
    private let eraser: any DiskEraser
    private let diskLocator: any DiskLocating
    private let volumeInspector: any VolumeInspecting
    private let inventoryScanner: any CardInventoryScanning
    private let copyVerifier: any CopyVerifying

    public init(
        eraser: any DiskEraser,
        diskLocator: any DiskLocating = DiskUtilLocator(),
        volumeInspector: any VolumeInspecting = FileSystemVolumeInspector(),
        inventoryScanner: any CardInventoryScanning = CardInventoryScanner(),
        copyVerifier: any CopyVerifying = SHA256CopyVerifier()
    ) {
        self.eraser = eraser
        self.diskLocator = diskLocator
        self.volumeInspector = volumeInspector
        self.inventoryScanner = inventoryScanner
        self.copyVerifier = copyVerifier
    }

    public func format(_ request: CardFormatRequest) async throws -> DiskTarget {
        let cardFacts = try facts(for: request.card.volumeURL)
        try checkIdentity(request: request, facts: cardFacts)
        guard !cardFacts.isInternal else { throw CardFormatRefusal.internalDrive }
        try checkOutputDrive(request: request, cardIdentity: cardFacts.identity)
        try checkPreviousWork(request)
        let current = try currentInventory(of: request.card)
        try checkCopies(in: current, request: request)
        try checkNothingNew(current: current, imported: request.importedInventory)
        let target = try locateDisk(for: request.card)
        try checkLocatedDisk(target, request: request)
        try checkIdentity(request: request, facts: facts(for: request.card.volumeURL))
        try await eraser.erase(target, format: request.format)
        return target
    }

    private func facts(for url: URL) throws -> VolumeFacts {
        guard let facts = volumeInspector.facts(for: url) else {
            throw CardFormatRefusal.diskUnavailable
        }
        return facts
    }

    private func checkIdentity(request: CardFormatRequest, facts: VolumeFacts) throws {
        guard request.card.identity.isSameVolume(as: request.importedCardIdentity) else {
            throw CardFormatRefusal.cardChanged
        }
        guard facts.identity.isSameVolume(as: request.card.identity) else {
            throw CardFormatRefusal.cardChanged
        }
    }

    private func checkOutputDrive(request: CardFormatRequest, cardIdentity: VolumeIdentity) throws {
        let outputURL = existingAncestor(of: request.outputFolder)
        let outputFacts = try facts(for: outputURL)
        guard !outputFacts.identity.isSameVolume(as: cardIdentity) else {
            throw CardFormatRefusal.driveHoldsOutput
        }
    }

    private func checkPreviousWork(_ request: CardFormatRequest) throws {
        guard request.failedCount == 0 else {
            throw CardFormatRefusal.previousFailures(request.failedCount)
        }
        guard request.skippedCount == 0 else {
            throw CardFormatRefusal.skippedFiles(request.skippedCount)
        }
    }

    private func currentInventory(of card: Card) throws -> CardInventory {
        do {
            return try inventoryScanner.scan(card: card)
        } catch {
            throw CardFormatRefusal.diskUnavailable
        }
    }

    private func checkCopies(in inventory: CardInventory, request: CardFormatRequest) throws {
        for recording in inventory.recordings {
            try checkRecording(recording, request: request)
        }
        let missingPhotos = inventory.photos.filter { !hasAuxiliaryCopy($0, request: request) }.count
        guard missingPhotos == 0 else { throw CardFormatRefusal.uncopiedPhotos(missingPhotos) }
        let missingOthers = inventory.otherFiles.filter { !hasAuxiliaryCopy($0, request: request) }.count
        guard missingOthers == 0 else { throw CardFormatRefusal.uncopiedOtherFiles(missingOthers) }
    }

    private func checkRecording(_ file: CardInventory.File, request: CardFormatRequest) throws {
        guard let copy = matchingCopy(for: file, in: request.verifiedCopies) else {
            throw CardFormatRefusal.missingOriginal(file.name)
        }
        guard copyVerifier.verify(copy), copyVerifier.original(file.url, matches: copy) else {
            throw CardFormatRefusal.changedOriginal(file.name)
        }
        guard copyIsOnAnotherDrive(copy, card: request.card) else {
            throw CardFormatRefusal.copyOnSameDrive(file.name)
        }
    }

    private func hasAuxiliaryCopy(_ file: CardInventory.File, request: CardFormatRequest) -> Bool {
        guard let copy = matchingCopy(for: file, in: request.verifiedCopies) else { return false }
        return copyVerifier.verify(copy) && copyVerifier.original(file.url, matches: copy)
            && copyIsOnAnotherDrive(copy, card: request.card)
    }

    private func matchingCopy(
        for file: CardInventory.File,
        in copies: [VerifiedCardCopy]
    ) -> VerifiedCardCopy? {
        copies.first { $0.relativePath == file.relativePath && $0.size == file.size }
    }

    private func copyIsOnAnotherDrive(_ copy: VerifiedCardCopy, card: Card) -> Bool {
        guard let facts = volumeInspector.facts(for: copy.copyURL) else { return false }
        return !facts.identity.isSameVolume(as: card.identity)
    }

    private func checkNothingNew(current: CardInventory, imported: CardInventory) throws {
        let known = Set(imported.allFiles.map { "\($0.relativePath)|\($0.size)" })
        let added = current.allFiles.filter { !known.contains("\($0.relativePath)|\($0.size)") }
        guard added.isEmpty else { throw CardFormatRefusal.newFiles(added.count) }
    }

    private func locateDisk(for card: Card) throws -> DiskTarget {
        do {
            return try diskLocator.disk(forMountedVolume: card.volumeURL)
        } catch {
            throw CardFormatRefusal.diskUnavailable
        }
    }

    private func checkLocatedDisk(_ target: DiskTarget, request: CardFormatRequest) throws {
        guard !target.isInternal, target.isRemovableOrExternal else {
            throw CardFormatRefusal.internalDrive
        }
        if let uuid = target.volumeUUID, uuid != request.card.identity.uuid {
            throw CardFormatRefusal.cardChanged
        }
        let outputURL = existingAncestor(of: request.outputFolder)
        let outputTarget: DiskTarget
        do {
            outputTarget = try diskLocator.disk(forMountedVolume: outputURL)
        } catch {
            throw CardFormatRefusal.diskUnavailable
        }
        guard outputTarget.wholeDiskIdentifier != target.wholeDiskIdentifier else {
            throw CardFormatRefusal.driveHoldsOutput
        }
    }

    private func existingAncestor(of url: URL) -> URL {
        var candidate = url.standardizedFileURL
        while !FileManager.default.fileExists(atPath: candidate.path) {
            let parent = candidate.deletingLastPathComponent()
            if parent.path == candidate.path { return candidate }
            candidate = parent
        }
        return candidate
    }
}
