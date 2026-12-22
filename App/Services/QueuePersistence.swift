// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineMedia

struct QueuePersistence {
    var store: QueueStore

    init(store: QueueStore = QueueStore(url: AppPaths.queue)) {
        self.store = store
    }

    func load() -> (document: QueueDocument, locations: [UUID: EntryLocation]) {
        let document = (try? store.loadRestored()) ?? .empty
        var locations: [UUID: EntryLocation] = [:]
        if let data = try? Data(contentsOf: AppPaths.locations),
            let stored = try? PropertyListDecoder().decode([String: EntryLocation].self, from: data)
        {
            for (key, value) in stored {
                if let id = UUID(uuidString: key) { locations[id] = value }
            }
        }
        return (document, locations)
    }

    func save(_ document: QueueDocument, locations: [UUID: EntryLocation]) {
        try? store.save(document)
        let stored = Dictionary(uniqueKeysWithValues: locations.map { ($0.key.uuidString, $0.value) })
        if let data = try? PropertyListEncoder().encode(stored) {
            try? FileManager.default.createDirectory(at: AppPaths.support, withIntermediateDirectories: true)
            try? data.write(to: AppPaths.locations, options: .atomic)
        }
    }
}

enum CardSessionStore {
    static func load() -> CardSession? {
        guard let data = try? Data(contentsOf: AppPaths.cardSession) else { return nil }
        return try? PropertyListDecoder().decode(CardSession.self, from: data)
    }

    static func save(_ session: CardSession?) {
        guard let session else {
            try? FileManager.default.removeItem(at: AppPaths.cardSession)
            return
        }
        try? FileManager.default.createDirectory(at: AppPaths.support, withIntermediateDirectories: true)
        if let data = try? PropertyListEncoder().encode(session) {
            try? data.write(to: AppPaths.cardSession, options: .atomic)
        }
    }
}
