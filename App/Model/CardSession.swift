// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineMedia

struct CardSession: Codable, Equatable {
    var card: Card
    var inventory: CardInventory
    var verifiedCopies: [VerifiedCardCopy]
    var failedCount = 0
    var skippedCount = 0
    var copiedFirst: Bool
    var outputRoot: URL
    var importedAt = Date()

    var cardUUID: String { card.identity.uuid }

    var recordings: Int { inventory.recordings.count }
    var photos: Int { inventory.photos.count }

    mutating func record(_ copies: [VerifiedCardCopy]) {
        for copy in copies where !verifiedCopies.contains(copy) {
            verifiedCopies.append(copy)
        }
    }

    func verifiedCopy(for file: CardInventory.File) -> VerifiedCardCopy? {
        verifiedCopies.first { $0.relativePath == file.relativePath && $0.size == file.size }
    }

    var photosCopied: Bool {
        inventory.photos.allSatisfy { verifiedCopy(for: $0) != nil }
    }

    var otherFilesCopied: Bool {
        inventory.otherFiles.allSatisfy { verifiedCopy(for: $0) != nil }
    }
}

enum CardBannerState: Equatable {
    case copying(copied: Int, total: Int, target: String)
    case copied
    case converting(cardName: String)
    case cardMissing(cardName: String)
    case outputMissing
    case formatted
    case failed(String)

    var canEject: Bool {
        switch self {
        case .copied, .formatted: return true
        default: return false
        }
    }

    var canChange: Bool {
        if case .copying = self { return true }
        return false
    }

    var canStop: Bool {
        if case .copying = self { return true }
        return false
    }
}

struct CardFormatOffer: Equatable {
    var cardName: String
    var cardCapacity: Int64?
    var canFormat: Bool
    var blockers: [String]
    var pendingPhotos: Int
    var pendingOtherFiles: Int
    var recordingsSafe: Int
    var canEject: Bool
}

struct CardSheetState: Equatable {
    var card: Card?
    var name = ""
    var location: URL?
    var copyFirst = true
    var remember = false
    var inventory: CardInventory?
    var totalDuration = 0.0
    var newRecordings = 0
    var alreadyImported = 0
    var spaceNeeded: Int64 = 0
    var availableSpace: Int64?
    var scan = UUID()
    var scanning = false
    var recordingsRead = 0
    var recordingsToRead = 0
    var scanFailed = false
    var nameReady = false
    var spaceWarning: String?
}

struct CardFormatConfirmation: Identifiable {
    let card: Card
    let cardCapacity: Int64?
    let inventory: CardInventory
    let verifiedCopies: [VerifiedCardCopy]
    let failedCount: Int
    let skippedCount: Int
    let format: CardFormat

    var id: String { card.identity.uuid }
}
