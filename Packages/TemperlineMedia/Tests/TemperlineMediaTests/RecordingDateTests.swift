// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import Testing
@testable import TemperlineMedia

@Suite("Recording dates")
struct RecordingDateTests {
    @Test("An in-stream date wins over the file date")
    func inStreamWins() throws {
        let stream = makeDate(2012, 8, 3)
        let modified = makeDate(2013, 1, 1)
        let resolved = try #require(
            RecordingDateResolver.resolve(
                inStream: stream,
                sourceModified: modified,
                now: makeDate(2026, 12, 22)
            )
        )
        #expect(resolved.date == stream)
        #expect(resolved.source == RecordingDate.Source.stream)
        #expect(!resolved.isImplausible)
    }

    @Test("The file modification date is the fallback")
    func modificationFallback() throws {
        let modified = makeDate(2012, 8, 3)
        let resolved = try #require(
            RecordingDateResolver.resolve(
                inStream: nil,
                sourceModified: modified,
                now: makeDate(2026, 12, 22)
            )
        )
        #expect(resolved.date == modified)
        #expect(resolved.source == RecordingDate.Source.fileModified)
    }

    @Test("No date at all resolves to nothing, never to today")
    func neverToday() {
        #expect(RecordingDateResolver.resolve(inStream: nil, sourceModified: nil) == nil)
    }

    @Test("Implausible dates are kept but flagged")
    func flagsImplausibleDates() throws {
        let now = makeDate(2026, 12, 22)
        let future = try #require(
            RecordingDateResolver.resolve(
                inStream: makeDate(2030, 1, 1),
                sourceModified: nil,
                now: now
            )
        )
        #expect(future.isImplausible)
        #expect(future.date == makeDate(2030, 1, 1))

        let ancient = try #require(
            RecordingDateResolver.resolve(
                inStream: makeDate(1980, 1, 1),
                sourceModified: nil,
                now: now
            )
        )
        #expect(ancient.isImplausible)

        let plausible = try #require(
            RecordingDateResolver.resolve(
                inStream: makeDate(2012, 8, 3),
                sourceModified: nil,
                now: now
            )
        )
        #expect(!plausible.isImplausible)
    }

    @Test("Dates survive time zones and daylight saving unchanged")
    func survivesTimeZones() throws {
        let newYork = try #require(TimeZone(identifier: "America/New_York"))
        let jakarta = try #require(TimeZone(identifier: "Asia/Jakarta"))
        let daylight = makeDate(2012, 7, 1, hour: 9, timeZone: newYork)
        let winter = makeDate(2012, 12, 1, hour: 9, timeZone: newYork)
        let first = try #require(
            RecordingDateResolver.resolve(inStream: daylight, sourceModified: nil)
        )
        let second = try #require(
            RecordingDateResolver.resolve(inStream: winter, sourceModified: nil)
        )
        #expect(first.date == daylight)
        #expect(second.date == winter)
        #expect(ImportName.day(daylight, timeZone: newYork) == "2012-07-01")
        #expect(ImportName.day(daylight, timeZone: jakarta) == "2012-07-01")
        #expect(ImportName.day(winter, timeZone: newYork) == "2012-12-01")
    }

    @Test("The suggested import name comes from the recording dates")
    func suggestsImportName() {
        let files = [
            CardInventory.File(
                url: URL(fileURLWithPath: "/card/a.MPG"),
                relativePath: "a.MPG",
                size: 1,
                modified: makeDate(2012, 8, 17)
            ),
            CardInventory.File(
                url: URL(fileURLWithPath: "/card/b.MPG"),
                relativePath: "b.MPG",
                size: 1,
                modified: makeDate(2012, 8, 3)
            ),
        ]
        #expect(
            ImportName.suggest(
                for: files,
                now: makeDate(2026, 12, 22),
                timeZone: TimeZone(identifier: "UTC")!
            ) == "Handycam 2012-08-03 to 2012-08-17"
        )
    }

    @Test("One day gives one date, and missing dates fall back to today")
    func suggestsSingleDayAndFallback() {
        let utc = TimeZone(identifier: "UTC")!
        let now = makeDate(2026, 12, 22)
        let sameDay = [
            CardInventory.File(
                url: URL(fileURLWithPath: "/card/a.MPG"),
                relativePath: "a.MPG",
                size: 1,
                modified: makeDate(2012, 8, 3, hour: 8)
            ),
            CardInventory.File(
                url: URL(fileURLWithPath: "/card/b.MPG"),
                relativePath: "b.MPG",
                size: 1,
                modified: makeDate(2012, 8, 3, hour: 20)
            ),
        ]
        #expect(
            ImportName.suggest(for: sameDay, now: now, timeZone: utc)
                == "Handycam 2012-08-03"
        )
        let noDates = [
            CardInventory.File(
                url: URL(fileURLWithPath: "/card/c.MPG"),
                relativePath: "c.MPG",
                size: 1,
                modified: nil
            )
        ]
        #expect(ImportName.suggest(for: noDates, now: now, timeZone: utc) == "Handycam 2026-12-22")
        let implausible = [
            CardInventory.File(
                url: URL(fileURLWithPath: "/card/d.MPG"),
                relativePath: "d.MPG",
                size: 1,
                modified: makeDate(1980, 1, 1)
            )
        ]
        #expect(ImportName.suggest(for: implausible, now: now, timeZone: utc) == "Handycam 2026-12-22")
    }
}
