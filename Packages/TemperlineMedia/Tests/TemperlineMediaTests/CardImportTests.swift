// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import Synchronization
import Testing
@testable import TemperlineMedia

@Suite("Card import")
struct CardImportTests {
    @Test("A copy is verified and keeps the source dates")
    func copiesAndPreservesDates() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let volume = try makeCardVolume(in: temp.url)
        let modified = Date(timeIntervalSince1970: 1_345_000_000)
        let recording = volume.appendingPathComponent("MP_ROOT/101PNV01/M2U00001.MPG")
        try FileManager.default.setAttributes(
            [.modificationDate: modified],
            ofItemAtPath: recording.path
        )
        let card = try detectCard(at: volume)
        let inventory = try CardInventoryScanner().scan(card: card)
        let destination = temp.url.appendingPathComponent("out", isDirectory: true)
        let summary = try CardImporter().copy(
            inventory.recordings,
            from: card,
            to: destination
        )
        #expect(summary.isComplete)
        let copied = try #require(summary.copied.first)
        let destinationHash = try FileHash.sha256(of: copied.destination)
        #expect(destinationHash == copied.sha256)
        let attributes = try FileManager.default.attributesOfItem(
            atPath: copied.destination.path
        )
        let copiedDate = attributes[.modificationDate] as? Date
        #expect(abs((copiedDate ?? .distantPast).timeIntervalSince(modified)) < 1)
    }

    @Test("A bad copy is retried once, and succeeds when the retry is clean")
    func retriesOnce() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let volume = try makeCardVolume(in: temp.url)
        let card = try detectCard(at: volume)
        let inventory = try CardInventoryScanner().scan(card: card)
        let attempts = Mutex(0)
        let importer = CardImporter(
            hooks: CardImportHooks(afterCopyBeforeVerify: { url in
                let attempt = attempts.withLock { value in
                    value += 1
                    return value
                }
                if attempt == 1 {
                    try Data("corrupt".utf8).write(to: url)
                }
            })
        )
        let summary = try importer.copy(
            inventory.recordings,
            from: card,
            to: temp.url.appendingPathComponent("out", isDirectory: true)
        )
        #expect(summary.copied.count == 1)
        #expect(summary.failed.isEmpty)
        #expect(attempts.withLock { $0 } == 2)
    }

    @Test("A copy that keeps failing is marked failed and leaves no temporary file")
    func failsAfterRetry() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let volume = try makeCardVolume(in: temp.url)
        let card = try detectCard(at: volume)
        let inventory = try CardInventoryScanner().scan(card: card)
        let destination = temp.url.appendingPathComponent("out", isDirectory: true)
        let importer = CardImporter(
            hooks: CardImportHooks(afterCopyBeforeVerify: { url in
                try Data("corrupt".utf8).write(to: url)
            })
        )
        let summary = try importer.copy(inventory.recordings, from: card, to: destination)
        #expect(summary.failed.count == 1)
        #expect(summary.copied.isEmpty)
        let leftovers = try allFiles(in: destination)
        #expect(leftovers.isEmpty)
    }

    @Test("A card removed midway stops the import")
    func cardRemovedMidway() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let volume = try makeCardVolume(in: temp.url)
        try temp.write("CARD/MP_ROOT/101PNV01/M2U00002.MPG")
        let card = try detectCard(at: volume)
        let inventory = try CardInventoryScanner().scan(card: card)
        let volumeURL = volume
        let summary = try CardImporter().copy(
            inventory.recordings,
            from: card,
            to: temp.url.appendingPathComponent("out", isDirectory: true),
            progress: { completed, _ in
                if completed == 1 {
                    try? FileManager.default.removeItem(at: volumeURL)
                }
            }
        )
        #expect(summary.interrupted)
        #expect(summary.copied.count == 1)
    }

    @Test("An import is refused when the destination is too small")
    func refusesWhenDestinationIsFull() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let volume = try makeCardVolume(in: temp.url)
        let card = try detectCard(at: volume)
        let inventory = try CardInventoryScanner().scan(card: card)
        let importer = CardImporter(
            hooks: CardImportHooks(availableCapacity: { _ in 1 })
        )
        #expect(throws: CardImportError.self) {
            try importer.copy(
                inventory.recordings,
                from: card,
                to: temp.url.appendingPathComponent("out", isDirectory: true)
            )
        }
    }

    @Test("An existing original with a different hash is kept and the new copy gets its own name")
    func keepsExistingOriginal() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let volume = try makeCardVolume(in: temp.url)
        let card = try detectCard(at: volume)
        let inventory = try CardInventoryScanner().scan(card: card)
        let destination = temp.url.appendingPathComponent("out", isDirectory: true)
        let first = try CardImporter().copy(inventory.recordings, from: card, to: destination)
        let existing = try #require(first.copied.first?.destination)
        let archive = Data("archive".utf8)
        try archive.write(to: existing)
        let second = try CardImporter().copy(inventory.recordings, from: card, to: destination)
        let copy = try #require(second.copied.first)
        #expect(copy.destination != existing)
        #expect(copy.destination.lastPathComponent == "M2U00001 2.MPG")
        #expect(try Data(contentsOf: existing) == archive)
        #expect(try FileHash.sha256(of: copy.destination) == copy.sha256)
        let third = try CardImporter().copy(inventory.recordings, from: card, to: destination)
        #expect(third.copied.first?.destination == copy.destination)
        #expect(third.copied.first?.wasResumed == true)
    }

    @Test("A second import of the same card is recognised and resumed")
    func secondImportIsResumed() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let volume = try makeCardVolume(in: temp.url)
        let card = try detectCard(at: volume)
        let inventory = try CardInventoryScanner().scan(card: card)
        let destination = temp.url.appendingPathComponent("out", isDirectory: true)
        _ = try CardImporter().copy(inventory.recordings, from: card, to: destination)
        var ledger = ImportLedger()
        ledger.record(inventory.recordings, on: card.identity)
        #expect(ledger.newFiles(from: inventory.recordings, on: card.identity).isEmpty)
        let second = try CardImporter().copy(inventory.recordings, from: card, to: destination)
        #expect(second.copied.count == 1)
        let allResumed = second.copied.allSatisfy { $0.wasResumed }
        #expect(allResumed)
    }

    @Test("Importing never changes the card")
    func cardIsUnchanged() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let volume = try makeCardVolume(in: temp.url)
        try temp.write("CARD/DCIM/100MSDCF/DSC00001.JPG")
        try temp.write("CARD/MP_ROOT/101PNV01/M2U00001.THM")
        let before = try snapshotFiles(in: volume)
        let card = try detectCard(at: volume)
        let inventory = try CardInventoryScanner().scan(card: card)
        _ = try CardImporter().copy(
            inventory.allFiles,
            from: card,
            to: temp.url.appendingPathComponent("out", isDirectory: true)
        )
        let after = try snapshotFiles(in: volume)
        #expect(before == after)
    }

    @Test("The ledger round-trips and only keeps new recordings")
    func ledgerRoundTrip() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let identity = VolumeIdentity(uuid: "card-1", name: "NO NAME")
        let file = CardInventory.File(
            url: temp.url.appendingPathComponent("M2U00001.MPG"),
            relativePath: "MP_ROOT/101PNV01/M2U00001.MPG",
            size: 1024,
            modified: makeDate(2012, 8, 3)
        )
        var ledger = ImportLedger()
        ledger.record(file, on: identity)
        let url = temp.url.appendingPathComponent("ledger.plist")
        try ledger.save(to: url)
        let loaded = try ImportLedger.load(from: url)
        #expect(loaded == ledger)
        #expect(loaded.newFiles(from: [file], on: identity).isEmpty)
        let other = VolumeIdentity(uuid: "card-2", name: "NO NAME")
        #expect(loaded.newFiles(from: [file], on: other).count == 1)
    }
}

func allFiles(in root: URL) throws -> [URL] {
    guard
        let enumerator = FileManager.default.enumerator(
            at: root,
            includingPropertiesForKeys: [.isRegularFileKey]
        )
    else { return [] }
    return enumerator.compactMap { $0 as? URL }.filter {
        (try? $0.resourceValues(forKeys: [.isRegularFileKey]))?.isRegularFile == true
    }
}
