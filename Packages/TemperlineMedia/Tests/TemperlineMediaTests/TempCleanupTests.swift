// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import Testing
@testable import TemperlineMedia

@Suite("Temporary files")
struct TempCleanupTests {
    @Test("Leftover temporary files are removed at launch and other files stay")
    func cleansTemporaryFiles() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        try temp.write(".temperline-A.MPG-1111.partial")
        try temp.write("nested/.temperline-B.MPG-2222.partial")
        try temp.write("keep.txt")
        let cleaner = TemporaryFileCleaner()
        let firstPass = try cleaner.clean(in: temp.url)
        #expect(firstPass == 1)
        #expect(!FileManager.default.fileExists(
            atPath: temp.url.appendingPathComponent(".temperline-A.MPG-1111.partial").path
        ))
        #expect(FileManager.default.fileExists(
            atPath: temp.url.appendingPathComponent("nested/.temperline-B.MPG-2222.partial").path
        ))
        let secondPass = try cleaner.clean(in: temp.url, recursive: true)
        #expect(secondPass == 1)
        #expect(FileManager.default.fileExists(
            atPath: temp.url.appendingPathComponent("keep.txt").path
        ))
    }

    @Test("A missing folder cleans nothing")
    func missingFolder() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let missing = temp.url.appendingPathComponent("missing", isDirectory: true)
        let removed = try TemporaryFileCleaner().clean(in: missing)
        #expect(removed == 0)
    }

    @Test("Temporary names are recognised by prefix and suffix")
    func recognisesNames() {
        let destination = URL(fileURLWithPath: "/out/A.mp4")
        let temporary = TemporaryFile.url(for: destination)
        #expect(TemporaryFile.isTemporary(temporary))
        #expect(temporary.deletingLastPathComponent().path == "/out")
        #expect(!TemporaryFile.isTemporary(destination))
    }
}
