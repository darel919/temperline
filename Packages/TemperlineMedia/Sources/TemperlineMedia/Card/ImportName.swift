// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public enum ImportName {
    public static func suggest(
        for files: [CardInventory.File],
        now: Date = Date(),
        timeZone: TimeZone = .current
    ) -> String {
        let dates = files
            .compactMap(\.modified)
            .filter { !RecordingDateResolver.isImplausible($0, now: now) }
        guard let earliest = dates.min(), let latest = dates.max() else {
            return "Handycam \(day(now, timeZone: timeZone))"
        }
        let first = day(earliest, timeZone: timeZone)
        let last = day(latest, timeZone: timeZone)
        return first == last ? "Handycam \(first)" : "Handycam \(first) to \(last)"
    }

    public static func day(_ date: Date, timeZone: TimeZone = .current) -> String {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.calendar = Calendar(identifier: .gregorian)
        formatter.timeZone = timeZone
        formatter.dateFormat = "yyyy-MM-dd"
        return formatter.string(from: date)
    }
}
