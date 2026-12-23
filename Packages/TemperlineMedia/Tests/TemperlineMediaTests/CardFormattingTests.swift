// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import Synchronization
import Testing
@testable import TemperlineMedia

@Suite("Card formatting")
struct CardFormattingTests {
    @Test("Formatting runs on a removable card once every condition passes")
    func formatsWhenEverythingPasses() async throws {
        let fixture = try Fixture()
        defer { fixture.temp.cleanup() }
        let (formatter, eraser) = fixture.formatter()
        let target = try await formatter.format(fixture.request())
        #expect(target == fixture.target)
        let erased = eraser.erased
        #expect(erased.count == 1)
        #expect(erased.first?.0 == fixture.target)
        #expect(erased.first?.1 == CardFormat(volumeName: "NO NAME"))
    }

    @Test("Formatting is refused on an internal drive")
    func refusesInternalDrive() async throws {
        var fixture = try Fixture()
        defer { fixture.temp.cleanup() }
        fixture.cardFacts = facts(fixture.cardURL, uuid: "card", isInternal: true)
        let (formatter, eraser) = fixture.formatter()
        await #expect(throws: CardFormatRefusal.internalDrive) {
            try await formatter.format(fixture.request())
        }
        #expect(eraser.erased.isEmpty)
    }

    @Test("Formatting is refused when the output folder is on the card")
    func refusesOutputOnCard() async throws {
        var fixture = try Fixture()
        defer { fixture.temp.cleanup() }
        fixture.outputFacts = facts(fixture.output, uuid: "card", isInternal: true)
        let (formatter, eraser) = fixture.formatter()
        await #expect(throws: CardFormatRefusal.driveHoldsOutput) {
            try await formatter.format(fixture.request())
        }
        #expect(eraser.erased.isEmpty)
    }

    @Test("Formatting is refused when the output folder shares the card's disk")
    func refusesOutputOnSameDisk() async throws {
        var fixture = try Fixture()
        defer { fixture.temp.cleanup() }
        let sharedDisk = DiskTarget(
            wholeDiskIdentifier: fixture.target.wholeDiskIdentifier,
            volumeDeviceIdentifier: "disk9s2",
            volumeUUID: "output",
            volumeName: "Out",
            totalSize: 1000,
            isInternal: true,
            isRemovable: false,
            isEjectable: false
        )
        fixture.outputTarget = sharedDisk
        fixture.locatorTargets[fixture.output.standardizedFileURL.path] = sharedDisk
        let (formatter, eraser) = fixture.formatter()
        await #expect(throws: CardFormatRefusal.driveHoldsOutput) {
            try await formatter.format(fixture.request())
        }
        #expect(eraser.erased.isEmpty)
    }

    @Test("Formatting is refused when the located disk is internal")
    func refusesInternalDiskTarget() async throws {
        var fixture = try Fixture()
        defer { fixture.temp.cleanup() }
        let internalTarget = DiskTarget(
            wholeDiskIdentifier: "disk0",
            volumeDeviceIdentifier: "disk0s2",
            volumeUUID: "card",
            volumeName: "Macintosh HD",
            totalSize: 1_000_000_000_000,
            isInternal: true,
            isRemovable: false,
            isEjectable: false
        )
        fixture.target = internalTarget
        fixture.locatorTargets[fixture.cardURL.standardizedFileURL.path] = internalTarget
        let (formatter, eraser) = fixture.formatter()
        await #expect(throws: CardFormatRefusal.internalDrive) {
            try await formatter.format(fixture.request())
        }
        #expect(eraser.erased.isEmpty)
    }

    @Test("Formatting is refused when the card was swapped")
    func refusesSwappedCard() async throws {
        var fixture = try Fixture()
        defer { fixture.temp.cleanup() }
        fixture.importedIdentity = VolumeIdentity(uuid: "another-card", name: "NO NAME")
        let (formatter, eraser) = fixture.formatter()
        await #expect(throws: CardFormatRefusal.cardChanged) {
            try await formatter.format(fixture.request())
        }
        #expect(eraser.erased.isEmpty)
    }

    @Test("Formatting is refused when a card without a UUID is swapped during the check")
    func refusesCardSwappedDuringCheck() async throws {
        var fixture = try Fixture()
        defer { fixture.temp.cleanup() }
        fixture.locatorTargets[fixture.cardURL.standardizedFileURL.path] = DiskTarget(
            wholeDiskIdentifier: "disk9", volumeDeviceIdentifier: "disk9s1", volumeUUID: nil,
            volumeName: "NO NAME", totalSize: 8_000_000_000, isInternal: false,
            isRemovable: true, isEjectable: true)
        fixture.factsSwappedInDuringScan = facts(fixture.cardURL, uuid: "swapped", isInternal: false)
        let (formatter, eraser) = fixture.formatter()
        await #expect(throws: CardFormatRefusal.cardChanged) {
            try await formatter.format(fixture.request())
        }
        #expect(eraser.erased.isEmpty)
    }

    @Test("Formatting is refused when an original has no verified copy")
    func refusesMissingOriginal() async throws {
        var fixture = try Fixture()
        defer { fixture.temp.cleanup() }
        fixture.copies = []
        fixture.validCopyPaths = []
        let (formatter, eraser) = fixture.formatter()
        await #expect(throws: CardFormatRefusal.missingOriginal("M2U00001.MPG")) {
            try await formatter.format(fixture.request())
        }
        #expect(eraser.erased.isEmpty)
    }

    @Test("Formatting is refused when the copy no longer matches")
    func refusesChangedCopy() async throws {
        var fixture = try Fixture()
        defer { fixture.temp.cleanup() }
        fixture.validCopyPaths = []
        let (formatter, eraser) = fixture.formatter()
        await #expect(throws: CardFormatRefusal.changedOriginal("M2U00001.MPG")) {
            try await formatter.format(fixture.request())
        }
        #expect(eraser.erased.isEmpty)
    }

    @Test("Formatting is refused when the card file changed after it was copied")
    func refusesRewrittenOriginal() async throws {
        var fixture = try Fixture()
        defer { fixture.temp.cleanup() }
        fixture.rewrittenOriginals = fixture.validCopyPaths
        let (formatter, eraser) = fixture.formatter()
        await #expect(throws: CardFormatRefusal.changedOriginal("M2U00001.MPG")) {
            try await formatter.format(fixture.request())
        }
        #expect(eraser.erased.isEmpty)
    }

    @Test("A card file that differs from its copy is detected on disk")
    func detectsRewrittenFile() throws {
        let fixture = try Fixture()
        defer { fixture.temp.cleanup() }
        let original = fixture.temp.url.appendingPathComponent("original.MPG")
        try Data("tape".utf8).write(to: original)
        let copy = VerifiedCardCopy(
            cardUUID: "card", relativePath: "original.MPG", size: 4, copyURL: original,
            sha256: try FileHash.sha256(of: original))
        #expect(SHA256CopyVerifier().original(original, matches: copy))
        try Data("new!".utf8).write(to: original)
        #expect(!SHA256CopyVerifier().original(original, matches: copy))
    }

    @Test("Formatting is refused when the copy sits on the card itself")
    func refusesCopyOnCard() async throws {
        var fixture = try Fixture()
        defer { fixture.temp.cleanup() }
        fixture.backupFacts = facts(fixture.backup, uuid: "card", isInternal: true)
        let (formatter, eraser) = fixture.formatter()
        await #expect(throws: CardFormatRefusal.copyOnSameDrive("M2U00001.MPG")) {
            try await formatter.format(fixture.request())
        }
        #expect(eraser.erased.isEmpty)
    }

    @Test("Formatting is refused while photos have no copy")
    func refusesUncopiedPhotos() async throws {
        var fixture = try Fixture()
        defer { fixture.temp.cleanup() }
        fixture.inventory.photos.append(
            CardInventory.File(
                url: fixture.cardURL.appendingPathComponent("DCIM/100MSDCF/DSC00001.JPG"),
                relativePath: "DCIM/100MSDCF/DSC00001.JPG",
                size: 50,
                modified: makeDate(2012, 8, 3)
            )
        )
        let (formatter, eraser) = fixture.formatter()
        await #expect(throws: CardFormatRefusal.uncopiedPhotos(1)) {
            try await formatter.format(fixture.request())
        }
        #expect(eraser.erased.isEmpty)
    }

    @Test("Formatting is refused when a recording appeared since the import")
    func refusesNewRecording() async throws {
        var fixture = try Fixture()
        defer { fixture.temp.cleanup() }
        let extra = CardInventory.File(
            url: fixture.cardURL.appendingPathComponent("MP_ROOT/101PNV01/M2U00002.MPG"),
            relativePath: "MP_ROOT/101PNV01/M2U00002.MPG",
            size: 100,
            modified: makeDate(2012, 8, 4)
        )
        fixture.inventory.recordings.append(extra)
        fixture.copies.append(
            VerifiedCardCopy(
                cardUUID: "card",
                relativePath: extra.relativePath,
                size: extra.size,
                copyURL: fixture.backup.appendingPathComponent(extra.name),
                sha256: "abc"
            )
        )
        fixture.validCopyPaths.insert(extra.relativePath)
        let (formatter, eraser) = fixture.formatter()
        await #expect(throws: CardFormatRefusal.newFiles(1)) {
            try await formatter.format(fixture.request())
        }
        #expect(eraser.erased.isEmpty)
    }

    @Test("Formatting is refused after a failure or a skip")
    func refusesAfterFailureOrSkip() async throws {
        var failed = try Fixture()
        defer { failed.temp.cleanup() }
        failed.failedCount = 1
        let (failedFormatter, failedEraser) = failed.formatter()
        await #expect(throws: CardFormatRefusal.previousFailures(1)) {
            try await failedFormatter.format(failed.request())
        }
        #expect(failedEraser.erased.isEmpty)

        var skipped = try Fixture()
        defer { skipped.temp.cleanup() }
        skipped.skippedCount = 2
        let (skippedFormatter, skippedEraser) = skipped.formatter()
        await #expect(throws: CardFormatRefusal.skippedFiles(2)) {
            try await skippedFormatter.format(skipped.request())
        }
        #expect(skippedEraser.erased.isEmpty)
    }

    @Test("Formatting is refused when the disk cannot be identified")
    func refusesUnknownDisk() async throws {
        var fixture = try Fixture()
        defer { fixture.temp.cleanup() }
        fixture.locatorTargets = [:]
        let (formatter, eraser) = fixture.formatter()
        await #expect(throws: CardFormatRefusal.diskUnavailable) {
            try await formatter.format(fixture.request())
        }
        #expect(eraser.erased.isEmpty)
    }
}
