// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public struct RecordingPart: Sendable, Hashable {
    public let url: URL
    public let size: Int64
    public let modified: Date?
    public let formatSignature: String?

    public init(url: URL, size: Int64, modified: Date?, formatSignature: String?) {
        self.url = url
        self.size = size
        self.modified = modified
        self.formatSignature = formatSignature
    }

    public var name: String { url.lastPathComponent }
}

public struct RecordingGroup: Sendable, Equatable {
    public let parts: [RecordingPart]

    public init(parts: [RecordingPart]) {
        self.parts = parts
    }

    public var isSplit: Bool { parts.count > 1 }
    public var totalSize: Int64 { parts.reduce(0) { $0 + $1.size } }
}

public enum SplitRecording {
    public static let nearFullSize: Int64 = 1_900_000_000
    public static let maximumGap: TimeInterval = 2 * 60 * 60

    public static func group(_ parts: [RecordingPart]) -> [RecordingGroup] {
        let sorted = parts.sorted {
            $0.name.localizedStandardCompare($1.name) == .orderedAscending
        }
        var groups: [RecordingGroup] = []
        var current: [RecordingPart] = []
        for part in sorted {
            if let previous = current.last, continues(previous, part) {
                current.append(part)
            } else {
                if !current.isEmpty { groups.append(RecordingGroup(parts: current)) }
                current = [part]
            }
        }
        if !current.isEmpty { groups.append(RecordingGroup(parts: current)) }
        return groups
    }

    private static func continues(_ previous: RecordingPart, _ next: RecordingPart) -> Bool {
        guard previous.size >= nearFullSize else { return false }
        guard
            let previousFormat = previous.formatSignature,
            let nextFormat = next.formatSignature,
            previousFormat == nextFormat
        else { return false }
        guard
            let previousDate = previous.modified,
            let nextDate = next.modified,
            nextDate >= previousDate,
            nextDate.timeIntervalSince(previousDate) <= maximumGap
        else { return false }
        guard let previousName = nameParts(previous.url), let nextName = nameParts(next.url) else {
            return false
        }
        return previousName.base == nextName.base && nextName.number == previousName.number + 1
    }

    private static func nameParts(_ url: URL) -> (base: String, number: Int)? {
        let stem = url.deletingPathExtension().lastPathComponent
        let digits = String(stem.reversed().prefix(while: { $0.isNumber }).reversed())
        guard !digits.isEmpty, let number = Int(digits) else { return nil }
        let base = String(stem.dropLast(digits.count))
        return (base, number)
    }
}
