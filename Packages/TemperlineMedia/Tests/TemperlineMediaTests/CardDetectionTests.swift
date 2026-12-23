// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import Testing
@testable import TemperlineMedia

@Suite("Card detection")
struct CardDetectionTests {
    @Test("The Handycam layout is detected when the probe confirms a recording")
    func detectsHandycamLayout() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let volume = try makeCardVolume(in: temp.url)
        let card = try detectCard(at: volume)
        #expect(card.recordingFolders.count == 1)
        #expect(card.recordingFolders[0].lastPathComponent == "101PNV01")
        #expect(card.identity.uuid == VolumeIdentity(volumeURL: volume)?.uuid)
    }

    @Test("Look-alike folders without valid video are ignored")
    func rejectsLookAlike() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let volume = try makeCardVolume(in: temp.url)
        let detector = CardDetector(probe: { _ in false })
        #expect(detector.detect(at: volume) == nil)
    }

    @Test("Other removable cards with video are detected only when asked")
    func detectsOtherCardsOnlyWhenAsked() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let volume = try temp.write("OTHER_CAMERA/VIDEO/clip.MPG")
            .deletingLastPathComponent().deletingLastPathComponent()
        let inspector = RemovableInspector()
        let handycam = CardDetector(volumeInspector: inspector, probe: { _ in true })
        let anyCard = CardDetector(scope: .anyCard, volumeInspector: inspector, probe: { _ in true })
        #expect(handycam.detect(at: volume) == nil)
        #expect(anyCard.detect(at: volume)?.recordingFolders.map(\.lastPathComponent) == ["VIDEO"])
        try temp.write("OTHER_CAMERA/VIDEO_TS/VTS_01_1.VOB")
        #expect(anyCard.detect(at: volume) == nil)
    }

    @Test("AVCHD-only volumes are ignored silently")
    func ignoresAVCHDOnly() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let volume = temp.url.appendingPathComponent("AVCHD_CARD", isDirectory: true)
        try temp.write("AVCHD_CARD/AVCHD/BDMV/STREAM/00000.MTS")
        let detector = CardDetector(probe: { _ in true })
        #expect(detector.detect(at: volume) == nil)
    }

    @Test("Empty cards and plain volumes are ignored silently")
    func ignoresEmptyAndPlainVolumes() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let empty = temp.url.appendingPathComponent("EMPTY", isDirectory: true)
        try FileManager.default.createDirectory(
            at: empty.appendingPathComponent("MP_ROOT", isDirectory: true),
            withIntermediateDirectories: true
        )
        let plain = try temp.write("PLAIN/notes.txt").deletingLastPathComponent()
        let detector = CardDetector(probe: { _ in true })
        #expect(detector.detect(at: empty) == nil)
        #expect(detector.detect(at: plain) == nil)
    }

    @Test("A card already connected at launch is found among the volumes")
    func findsCardPresentAtLaunch() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let volume = try makeCardVolume(in: temp.url)
        let plain = try temp.write("OTHER/readme.txt").deletingLastPathComponent()
        let detector = CardDetector(probe: { _ in true })
        let cards = detector.detect(in: [plain, volume, volume])
        #expect(cards.count == 1)
        #expect(cards[0].volumeURL.standardizedFileURL == volume.standardizedFileURL)
    }

    @Test("Inventory separates recordings, photos and other files")
    func inventoryClassifiesFiles() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let volume = try makeCardVolume(in: temp.url)
        try temp.write("CARD/DCIM/100MSDCF/DSC00001.JPG")
        try temp.write("CARD/MP_ROOT/101PNV01/M2U00001.THM")
        try temp.write("CARD/MP_ROOT/101PNV01/._M2U00001.MPG")
        let card = try detectCard(at: volume)
        let inventory = try CardInventoryScanner().scan(card: card)
        #expect(inventory.recordings.count == 1)
        #expect(inventory.photos.count == 1)
        #expect(inventory.otherFiles.count == 1)
        #expect(inventory.recordings[0].relativePath == "MP_ROOT/101PNV01/M2U00001.MPG")
        #expect(inventory.photos[0].relativePath == "DCIM/100MSDCF/DSC00001.JPG")
    }
}

private struct RemovableInspector: VolumeInspecting {
    func facts(for volume: URL) -> VolumeFacts? {
        VolumeFacts(
            identity: VolumeIdentity(uuid: "card", name: "OTHER"), mountPoint: volume,
            isInternal: false, isRemovable: true, isEjectable: true, totalCapacity: nil)
    }
}
