// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public enum PauseReason: String, Codable, Sendable, Equatable {
    case governor
    case previewPriority
    case cardRemoved
    case outputUnavailable
    case diskFull
    case lowPower
    case memoryPressure
    case thermal
}

public struct FinishedOutput: Codable, Sendable, Equatable, Hashable {
    public let url: URL
    public let finishedAt: Date
    public var repairedDamage: Bool?

    public init(url: URL, finishedAt: Date, repairedDamage: Bool? = nil) {
        self.url = url
        self.finishedAt = finishedAt
        self.repairedDamage = repairedDamage
    }
}

public enum QueueItemStatus: Codable, Sendable, Equatable, Hashable {
    case pending
    case running
    case paused(PauseReason)
    case finished(FinishedOutput)
    case failed(String)
    case cancelled
    case alreadyConverted

    public var isFinished: Bool {
        if case .finished = self { return true }
        return false
    }

    public var isPausedForCardRemoval: Bool {
        if case .paused(.cardRemoved) = self { return true }
        return false
    }

    public var isInterrupted: Bool {
        switch self {
        case .running, .paused: return true
        default: return false
        }
    }
}

public struct QueueItem: Codable, Sendable, Equatable, Identifiable {
    public let id: UUID
    public var source: URL
    public var parts: [URL]
    public var settings: ClipSettings
    public var status: QueueItemStatus
    public var addedAt: Date

    public init(
        id: UUID = UUID(),
        source: URL,
        parts: [URL] = [],
        settings: ClipSettings = .default,
        status: QueueItemStatus = .pending,
        addedAt: Date = Date()
    ) {
        self.id = id
        self.source = source
        self.parts = parts
        self.settings = settings
        self.status = status
        self.addedAt = addedAt
    }

    public var allSources: [URL] { [source] + parts }
}
