// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import Testing
@testable import TemperlineMedia

@Suite("Queue persistence")
struct QueuePersistenceTests {
    @Test("Settings keep their overrides and sliders through a round trip")
    func settingsRoundTrip() throws {
        let settings = ClipSettings(
            fieldOrder: .bottomFirst,
            shape: .sixteenByNine,
            autoColour: false,
            amount: 142,
            brightness: -12,
            contrast: 8,
            warmth: 4,
            colour: 21,
            remaster: false
        )
        let data = try JSONEncoder().encode(settings)
        let decoded = try JSONDecoder().decode(ClipSettings.self, from: data)
        #expect(decoded == settings)
        #expect(decoded.fieldOrder == ClipSettings.FieldOrder.bottomFirst)
        #expect(decoded.shape == ClipSettings.Shape.sixteenByNine)
        #expect(decoded.colour == 21)
        #expect(!decoded.remaster)
    }

    @Test("Settings saved before Remaster existed load with Remaster on")
    func settingsWithoutRemasterKey() throws {
        let legacy: [String: Any] = [
            "fieldOrder": "topFirst", "shape": "automatic", "autoColour": false, "amount": 142.0,
            "brightness": -12.0, "contrast": 8.0, "warmth": 4.0, "colour": 21.0,
        ]
        let data = try PropertyListSerialization.data(fromPropertyList: legacy, format: .xml, options: 0)
        let decoded = try PropertyListDecoder().decode(ClipSettings.self, from: data)
        #expect(decoded.remaster)
        #expect(!decoded.autoColour)
        #expect(decoded.amount == 142)
        #expect(decoded.fieldOrder == ClipSettings.FieldOrder.topFirst)
    }

    @Test("The queue round-trips through an atomic save")
    func queueRoundTrip() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let store = QueueStore(url: temp.url.appendingPathComponent("queue.plist"))
        var document = QueueDocument()
        document.items = [
            QueueItem(source: temp.url.appendingPathComponent("A.MPG")),
            QueueItem(
                source: temp.url.appendingPathComponent("B.MPG"),
                settings: ClipSettings(fieldOrder: .topFirst),
                status: .failed("Couldn't be read.")
            ),
        ]
        try store.save(document)
        let loaded = try store.load()
        #expect(loaded == document)
        let directory = try FileManager.default.contentsOfDirectory(atPath: temp.url.path)
        #expect(directory == ["queue.plist"])
    }

    @Test("Interrupted items restart from the beginning")
    func interruptedItemsRestart() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let store = QueueStore(url: temp.url.appendingPathComponent("queue.plist"))
        let finished = QueueItem(
            source: temp.url.appendingPathComponent("Done.MPG"),
            status: .finished(
                FinishedOutput(url: temp.url.appendingPathComponent("Done.mp4"), finishedAt: Date())
            )
        )
        let document = QueueDocument(items: [
            QueueItem(source: temp.url.appendingPathComponent("Running.MPG"), status: .running),
            QueueItem(
                source: temp.url.appendingPathComponent("Paused.MPG"),
                status: .paused(.thermal)
            ),
            finished,
        ])
        try store.save(document)
        let restored = try store.loadRestored()
        #expect(restored.items[0].status == QueueItemStatus.pending)
        #expect(restored.items[1].status == QueueItemStatus.pending)
        #expect(restored.items[2].status == finished.status)
        #expect(restored.finishedItems.count == 1)
        #expect(restored.activeItems.count == 2)
    }

    @Test("A corrupt queue file is reported, not crashed on")
    func corruptQueue() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let url = temp.url.appendingPathComponent("queue.plist")
        try Data("not a queue".utf8).write(to: url)
        let store = QueueStore(url: url)
        #expect(throws: QueueStoreError.self) { try store.load() }
    }

    @Test("A missing queue file loads as an empty queue")
    func missingQueue() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let store = QueueStore(url: temp.url.appendingPathComponent("queue.plist"))
        let loaded = try store.load()
        #expect(loaded == nil)
        let restored = try store.loadRestored()
        #expect(restored == QueueDocument.empty)
    }

    @Test("Completing an item records its output and date")
    func completesItem() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        var document = QueueDocument()
        let item = QueueItem(source: temp.url.appendingPathComponent("A.MPG"))
        document.items = [item]
        let output = temp.url.appendingPathComponent("A.mp4")
        let date = makeDate(2026, 12, 22)
        document.complete(item.id, output: output, at: date)
        let finished = try #require(document.finishedItems.first)
        #expect(finished.status == QueueItemStatus.finished(FinishedOutput(url: output, finishedAt: date)))
    }
}
