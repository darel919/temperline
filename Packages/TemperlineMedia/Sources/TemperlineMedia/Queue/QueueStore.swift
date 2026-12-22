// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public enum QueueStoreError: Error, Equatable, LocalizedError {
    case corrupted(URL)
    case unsupportedVersion(Int)

    public var errorDescription: String? {
        switch self {
        case .corrupted(let url):
            return "The queue file \(url.lastPathComponent) couldn't be read."
        case .unsupportedVersion(let version):
            return "The queue was saved by a newer version (\(version))."
        }
    }
}

public struct QueueStore: Sendable {
    public let url: URL

    public init(url: URL) {
        self.url = url
    }

    public func save(_ document: QueueDocument) throws {
        try FileManager.default.createDirectory(
            at: url.deletingLastPathComponent(),
            withIntermediateDirectories: true
        )
        let encoder = PropertyListEncoder()
        encoder.outputFormat = .binary
        let data = try encoder.encode(document)
        try data.write(to: url, options: .atomic)
    }

    public func load() throws -> QueueDocument? {
        guard FileManager.default.fileExists(atPath: url.path) else { return nil }
        do {
            let document = try PropertyListDecoder().decode(
                QueueDocument.self,
                from: Data(contentsOf: url)
            )
            guard document.version <= QueueDocument.currentVersion else {
                throw QueueStoreError.unsupportedVersion(document.version)
            }
            return document
        } catch let error as QueueStoreError {
            throw error
        } catch {
            throw QueueStoreError.corrupted(url)
        }
    }

    public func loadRestored() throws -> QueueDocument {
        (try load() ?? .empty).restored()
    }
}
