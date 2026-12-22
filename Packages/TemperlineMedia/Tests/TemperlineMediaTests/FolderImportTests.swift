// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import Testing
@testable import TemperlineMedia

@Suite("Folder import")
struct FolderImportTests {
    @Test("Folders are scanned recursively with a skipped count")
    func scansRecursively() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        try temp.write("input/A.mpg")
        try temp.write("input/sub/B.MPG")
        try temp.write("input/sub/notes.txt")
        try temp.write("input/sub/C.vob")
        let scan = try FolderScanner.scan(input: temp.url.appendingPathComponent("input"))
        #expect(scan.added.map(\.relativePath) == ["A.mpg", "sub/B.MPG", "sub/C.vob"])
        #expect(scan.skipped == 1)
        #expect(scan.alreadyConverted.isEmpty)
    }

    @Test("The output folder inside the input folder is never scanned")
    func skipsOutputInsideInput() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let input = temp.url.appendingPathComponent("input", isDirectory: true)
        let output = input.appendingPathComponent("Converted", isDirectory: true)
        try temp.write("input/A.mpg")
        try temp.write("input/Converted/A.mpg")
        try temp.write("input/Converted/deeper/B.mpg")
        let scan = try FolderScanner.scan(input: input, output: output)
        #expect(scan.added.map(\.relativePath) == ["A.mpg"])
        #expect(scan.skipped == 0)
    }

    @Test("A second import marks clips that are already converted")
    func secondImportMarksConverted() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let input = temp.url.appendingPathComponent("input", isDirectory: true)
        let output = temp.url.appendingPathComponent("output", isDirectory: true)
        try temp.write("input/A.mpg")
        try temp.write("input/sub/B.mpeg")
        try temp.write("output/A.mp4")
        try temp.write("output/sub/B 2.mp4")
        let scan = try FolderScanner.scan(input: input, output: output)
        #expect(scan.added.isEmpty)
        #expect(scan.alreadyConverted.map(\.relativePath) == ["A.mpg", "sub/B.mpeg"])
    }

    @Test("Destination folders are recreated and names never overwrite")
    func preparesDestination() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        let output = temp.url.appendingPathComponent("output", isDirectory: true)
        let clip = FolderClip(
            url: temp.url.appendingPathComponent("input/sub/D.mpg"),
            relativePath: "sub/D.mpg"
        )
        try temp.write("output/sub/D.mp4")
        let destination = try FolderScanner.prepareDestination(
            for: clip,
            in: output,
            fileExtension: "mp4"
        )
        #expect(destination.lastPathComponent == "D 2.mp4")
        #expect(destination.deletingLastPathComponent().lastPathComponent == "sub")
        #expect(FileManager.default.fileExists(
            atPath: destination.deletingLastPathComponent().path
        ))
    }
}
