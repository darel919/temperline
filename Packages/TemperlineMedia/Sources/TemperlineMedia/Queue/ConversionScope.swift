// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

public enum ConversionScope {
    public static func targets(in items: [QueueItem], selection: Set<UUID>) -> [QueueItem] {
        let scoped = selection.isEmpty ? items : items.filter { selection.contains($0.id) }
        let waiting = scoped.filter(\.status.awaitsConversion)
        guard waiting.isEmpty, !selection.isEmpty else { return waiting }
        return scoped.filter(\.status.canConvertAgain)
    }
}

extension QueueItemStatus {
    public var awaitsConversion: Bool {
        switch self {
        case .pending, .cancelled, .failed: true
        case .running, .paused, .finished, .alreadyConverted: false
        }
    }

    public var canConvertAgain: Bool {
        switch self {
        case .finished, .alreadyConverted: true
        case .pending, .running, .paused, .failed, .cancelled: false
        }
    }
}
