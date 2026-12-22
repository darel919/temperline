// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public struct QueueDocument: Codable, Sendable, Equatable {
    public static let currentVersion = 1

    public var version: Int
    public var items: [QueueItem]

    public init(version: Int = QueueDocument.currentVersion, items: [QueueItem] = []) {
        self.version = version
        self.items = items
    }

    public static let empty = QueueDocument()

    public var finishedItems: [QueueItem] { items.filter { $0.status.isFinished } }

    public var activeItems: [QueueItem] {
        items.filter { item in
            switch item.status {
            case .pending, .running, .paused: return true
            default: return false
            }
        }
    }

    public func restored() -> QueueDocument {
        var restored = self
        restored.items = items.map { item in
            var item = item
            if item.status.isInterrupted { item.status = .pending }
            return item
        }
        return restored
    }

    public mutating func complete(_ itemID: UUID, output: URL, at date: Date = Date()) {
        guard let index = items.firstIndex(where: { $0.id == itemID }) else { return }
        items[index].status = .finished(FinishedOutput(url: output, finishedAt: date))
    }
}
