// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import Testing
import TemperlineMPEG

@testable import TemperlineMedia

struct ClipCacheTests {
    private let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)

    private func source(_ contents: String) throws -> URL {
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        let url = root.appendingPathComponent("clip.mpg")
        try Data(contents.utf8).write(to: url)
        return url
    }

    @Test func aStoredThumbnailComesBackForTheSameFileAndBuild() throws {
        defer { try? FileManager.default.removeItem(at: root) }
        let clip = try source("first")
        let cache = ClipCache(directory: root.appendingPathComponent("cache"), build: "1")
        try cache.store(Data([1, 2, 3]), for: clip, kind: .thumbnail)

        #expect(cache.load(.thumbnail, for: clip) == Data([1, 2, 3]))
        #expect(cache.load(.analysis, for: clip) == nil)
    }

    @Test func aChangedFileOrBuildIsNotServedFromTheCache() throws {
        defer { try? FileManager.default.removeItem(at: root) }
        let clip = try source("first")
        let directory = root.appendingPathComponent("cache")
        try ClipCache(directory: directory, build: "1").store(Data([1]), for: clip, kind: .thumbnail)

        #expect(ClipCache(directory: directory, build: "2").load(.thumbnail, for: clip) == nil)
        _ = try source("a longer second recording")
        #expect(ClipCache(directory: directory, build: "1").load(.thumbnail, for: clip) == nil)
    }

    @Test func pruningKeepsTheNewestEntries() throws {
        defer { try? FileManager.default.removeItem(at: root) }
        let clip = try source("first")
        let directory = root.appendingPathComponent("cache")
        for build in 0..<5 {
            try ClipCache(directory: directory, build: "\(build)").store(Data([1]), for: clip, kind: .thumbnail)
        }

        ClipCache(directory: directory, build: "0").prune(keeping: 2)

        #expect(try FileManager.default.contentsOfDirectory(atPath: directory.path).count == 2)
    }
}
