// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import Testing
@testable import TemperlineMedia

@Suite("Output naming")
struct OutputNamingTests {
    @Test("The first name has no number")
    func firstName() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let source = temp.url.appendingPathComponent("M2U00001.MPG")
        let destination = OutputNaming.uniqueURL(
            for: source,
            fileExtension: "mp4",
            in: temp.url
        )
        #expect(destination.lastPathComponent == "M2U00001.mp4")
    }

    @Test("Existing names move to 2, 3 and so on, never overwriting")
    func neverOverwrites() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let source = temp.url.appendingPathComponent("holiday.MPG")
        try temp.write("holiday.mp4")
        var destination = OutputNaming.uniqueURL(
            for: source,
            fileExtension: "mp4",
            in: temp.url
        )
        #expect(destination.lastPathComponent == "holiday 2.mp4")
        try temp.write("holiday 2.mp4")
        destination = OutputNaming.uniqueURL(for: source, fileExtension: "mp4", in: temp.url)
        #expect(destination.lastPathComponent == "holiday 3.mp4")
        try temp.write("holiday 3.mp4")
        destination = OutputNaming.uniqueURL(for: source, fileExtension: "mp4", in: temp.url)
        #expect(destination.lastPathComponent == "holiday 4.mp4")
        #expect(!FileManager.default.fileExists(atPath: destination.path))
    }

    @Test("A leading dot in the extension is accepted")
    func acceptsLeadingDot() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let source = temp.url.appendingPathComponent("clip.MPG")
        let destination = OutputNaming.uniqueURL(for: source, fileExtension: ".mov", in: temp.url)
        #expect(destination.lastPathComponent == "clip.mov")
    }
}
