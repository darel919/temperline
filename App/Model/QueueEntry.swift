// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import Foundation
import TemperlineMedia
import TemperlineMPEG

enum AnalysisPhase: Equatable {
    case waiting
    case running
    case ready
    case failed(String)

    var isRunning: Bool { self == .running }
    var isReady: Bool { self == .ready }
}

struct EntryLocation: Codable, Equatable {
    var relativeDirectory = ""
    var outputBasePath: String?
    var cardUUID: String?
    var directFromCard = false

    var outputBase: URL? {
        outputBasePath.map { URL(fileURLWithPath: $0) }
    }
}

struct QueueEntry: Identifiable {
    var item: QueueItem
    var analysis: ClipAnalysis?
    var analysisPhase: AnalysisPhase = .waiting
    var thumbnail: NSImage?
    var partDuration: Double = 0
    var progress: Double?
    var rate: Double?
    var pauseReason: PauseReason?
    var pauseDetail: String?

    var id: UUID { item.id }
    var url: URL { item.source }

    var duration: Double {
        (analysis?.info.duration.seconds ?? 0) + partDuration
    }

    var info: ClipInfo? { analysis?.info }

    var trimBounds: ClosedRange<Double> {
        (item.settings.trim ?? TrimRange()).bounds(duration: duration)
    }

    var outputDuration: Double {
        trimBounds.upperBound - trimBounds.lowerBound
    }

    var status: QueueItemStatus {
        get { item.status }
        set { item.status = newValue }
    }

    var isConvertible: Bool {
        switch item.status {
        case .pending, .cancelled, .failed: return true
        default: return false
        }
    }

    var isRepeatable: Bool {
        switch item.status {
        case .finished, .alreadyConverted: return true
        default: return false
        }
    }

    var isActive: Bool {
        switch item.status {
        case .running, .paused: return true
        default: return false
        }
    }
}

struct ImportSummary: Equatable {
    var added = 0
    var skipped = 0
    var alreadyConverted = 0
}
