// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public struct RecordingDate: Sendable, Equatable, Codable {
    public enum Source: String, Sendable, Codable {
        case stream
        case fileModified
    }

    public let date: Date
    public let source: Source
    public let isImplausible: Bool

    public init(date: Date, source: Source, isImplausible: Bool) {
        self.date = date
        self.source = source
        self.isImplausible = isImplausible
    }
}

public enum RecordingDateResolver {
    public static let earliestPlausible = Date(timeIntervalSince1970: 788_918_400)
    public static let futureTolerance: TimeInterval = 24 * 60 * 60

    public static func resolve(
        inStream: Date?,
        sourceModified: Date?,
        now: Date = Date()
    ) -> RecordingDate? {
        let candidate: (date: Date, source: RecordingDate.Source)
        if let inStream {
            candidate = (inStream, .stream)
        } else if let sourceModified {
            candidate = (sourceModified, .fileModified)
        } else {
            return nil
        }
        return RecordingDate(
            date: candidate.date,
            source: candidate.source,
            isImplausible: isImplausible(candidate.date, now: now)
        )
    }

    public static func isImplausible(_ date: Date, now: Date = Date()) -> Bool {
        date < earliestPlausible || date > now.addingTimeInterval(futureTolerance)
    }
}
