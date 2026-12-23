// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import Synchronization
@testable import TemperlineMedia

func facts(_ url: URL, uuid: String, isInternal: Bool) -> VolumeFacts {
    VolumeFacts(
        identity: VolumeIdentity(uuid: uuid, name: url.lastPathComponent),
        mountPoint: url,
        isInternal: isInternal,
        isRemovable: !isInternal,
        isEjectable: !isInternal,
        totalCapacity: 8_000_000_000
    )
}

private final class FakeVolumeInspector: VolumeInspecting {
    private let storage: Mutex<[String: VolumeFacts]>

    init(factsByPath: [String: VolumeFacts]) {
        storage = Mutex(factsByPath)
    }

    func replace(_ facts: VolumeFacts, at url: URL) {
        storage.withLock { $0[url.standardizedFileURL.path] = facts }
    }

    func facts(for volume: URL) -> VolumeFacts? {
        let factsByPath = storage.withLock { $0 }
        var candidate = volume.standardizedFileURL
        while true {
            if let facts = factsByPath[candidate.path] { return facts }
            let parent = candidate.deletingLastPathComponent()
            if parent.path == candidate.path { return nil }
            candidate = parent
        }
    }
}

private struct FakeLocator: DiskLocating {
    let targets: [String: DiskTarget]

    func disk(forMountedVolume url: URL) throws -> DiskTarget {
        guard let target = targets[url.standardizedFileURL.path] else {
            throw DiskLocationError.notMounted(url)
        }
        return target
    }
}

final class FakeEraser: DiskEraser, Sendable {
    private let storage = Mutex<[(DiskTarget, CardFormat)]>([])

    var erased: [(DiskTarget, CardFormat)] { storage.withLock { $0 } }

    func erase(_ target: DiskTarget, format: CardFormat) async throws {
        storage.withLock { $0.append((target, format)) }
    }
}

private struct FakeInventoryScanner: CardInventoryScanning {
    let inventory: CardInventory
    let onScan: @Sendable () -> Void

    func scan(card: Card) throws -> CardInventory {
        onScan()
        return inventory
    }
}

private struct FakeVerifier: CopyVerifying {
    let valid: Set<String>
    let rewritten: Set<String>

    func original(_ url: URL, matches copy: VerifiedCardCopy) -> Bool { !rewritten.contains(copy.relativePath) }

    func verify(_ copy: VerifiedCardCopy) -> Bool { valid.contains(copy.relativePath) }
}

struct Fixture {
    let temp: TempDirectory
    let cardURL: URL
    let output: URL
    let backup: URL
    let cardIdentity: VolumeIdentity
    var inventory: CardInventory
    var importedInventory: CardInventory
    var copies: [VerifiedCardCopy]
    var validCopyPaths: Set<String>
    var rewrittenOriginals: Set<String> = []
    var cardFacts: VolumeFacts
    var outputFacts: VolumeFacts
    var backupFacts: VolumeFacts
    var target: DiskTarget
    var outputTarget: DiskTarget
    var locatorTargets: [String: DiskTarget]
    var failedCount = 0
    var skippedCount = 0
    var importedIdentity: VolumeIdentity?
    var factsSwappedInDuringScan: VolumeFacts?

    init() throws {
        temp = try TempDirectory()
        cardURL = temp.url.appendingPathComponent("CARD", isDirectory: true)
        output = temp.url.appendingPathComponent("Out", isDirectory: true)
        backup = temp.url.appendingPathComponent("Backup", isDirectory: true)
        for url in [cardURL, output, backup] {
            try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        }
        cardIdentity = VolumeIdentity(uuid: "card", name: "NO NAME")
        let recording = CardInventory.File(
            url: cardURL.appendingPathComponent("MP_ROOT/101PNV01/M2U00001.MPG"),
            relativePath: "MP_ROOT/101PNV01/M2U00001.MPG",
            size: 100,
            modified: makeDate(2012, 8, 3)
        )
        inventory = CardInventory(recordings: [recording])
        importedInventory = inventory
        copies = [
            VerifiedCardCopy(
                cardUUID: "card",
                relativePath: recording.relativePath,
                size: recording.size,
                copyURL: backup.appendingPathComponent(recording.name),
                sha256: "abc"
            )
        ]
        validCopyPaths = [recording.relativePath]
        cardFacts = facts(cardURL, uuid: "card", isInternal: false)
        outputFacts = facts(output, uuid: "output", isInternal: true)
        backupFacts = facts(backup, uuid: "backup", isInternal: true)
        target = DiskTarget(
            wholeDiskIdentifier: "disk9",
            volumeDeviceIdentifier: "disk9s1",
            volumeUUID: "card",
            volumeName: "NO NAME",
            totalSize: 8_000_000_000,
            isInternal: false,
            isRemovable: true,
            isEjectable: true
        )
        outputTarget = DiskTarget(
            wholeDiskIdentifier: "disk0",
            volumeDeviceIdentifier: "disk0s2",
            volumeUUID: "output",
            volumeName: "Macintosh HD",
            totalSize: 1_000_000_000_000,
            isInternal: true,
            isRemovable: false,
            isEjectable: false
        )
        locatorTargets = [
            cardURL.standardizedFileURL.path: target,
            output.standardizedFileURL.path: outputTarget,
        ]
    }

    func request() -> CardFormatRequest {
        CardFormatRequest(
            card: Card(
                volumeURL: cardURL,
                identity: cardIdentity,
                recordingFolders: [cardURL.appendingPathComponent("MP_ROOT/101PNV01")]
            ),
            importedCardIdentity: importedIdentity ?? cardIdentity,
            importedInventory: importedInventory,
            verifiedCopies: copies,
            failedCount: failedCount,
            skippedCount: skippedCount,
            outputFolder: output,
            format: CardFormat(volumeName: "NO NAME")
        )
    }

    func formatter() -> (CardFormatter, FakeEraser) {
        let eraser = FakeEraser()
        let inspector = FakeVolumeInspector(
            factsByPath: [
                cardURL.standardizedFileURL.path: cardFacts,
                output.standardizedFileURL.path: outputFacts,
                backup.standardizedFileURL.path: backupFacts,
            ]
        )
        let swapped = factsSwappedInDuringScan
        let card = cardURL
        let formatter = CardFormatter(
            eraser: eraser,
            diskLocator: FakeLocator(targets: locatorTargets),
            volumeInspector: inspector,
            inventoryScanner: FakeInventoryScanner(inventory: inventory) {
                if let swapped { inspector.replace(swapped, at: card) }
            },
            copyVerifier: FakeVerifier(valid: validCopyPaths, rewritten: rewrittenOriginals)
        )
        return (formatter, eraser)
    }
}
