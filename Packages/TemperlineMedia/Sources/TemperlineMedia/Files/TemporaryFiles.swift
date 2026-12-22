// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public enum TemporaryFile {
    public static let prefix = ".temperline-"
    public static let suffix = ".partial"

    public static func url(for destination: URL, id: UUID = UUID()) -> URL {
        let directory = destination.deletingLastPathComponent()
        let name = "\(prefix)\(destination.lastPathComponent)-\(id.uuidString)\(suffix)"
        return directory.appendingPathComponent(name)
    }

    public static func isTemporary(_ url: URL) -> Bool {
        let name = url.lastPathComponent
        return name.hasPrefix(prefix) && name.hasSuffix(suffix)
    }
}

public struct TemporaryFileCleaner: Sendable {
    public init() {}

    @discardableResult
    public func clean(in directory: URL, recursive: Bool = false) throws -> Int {
        guard FileManager.default.fileExists(atPath: directory.path) else { return 0 }
        let urls = try candidates(in: directory, recursive: recursive)
        var removed = 0
        for url in urls where TemporaryFile.isTemporary(url) {
            guard isRegularFile(url) else { continue }
            try FileManager.default.removeItem(at: url)
            removed += 1
        }
        return removed
    }

    private func candidates(in directory: URL, recursive: Bool) throws -> [URL] {
        if recursive {
            guard
                let enumerator = FileManager.default.enumerator(
                    at: directory,
                    includingPropertiesForKeys: [.isRegularFileKey],
                    options: [.skipsPackageDescendants]
                )
            else { return [] }
            return enumerator.compactMap { $0 as? URL }
        }
        return try FileManager.default.contentsOfDirectory(
            at: directory,
            includingPropertiesForKeys: [.isRegularFileKey],
            options: []
        )
    }

    private func isRegularFile(_ url: URL) -> Bool {
        (try? url.resourceValues(forKeys: [.isRegularFileKey]))?.isRegularFile == true
    }
}
