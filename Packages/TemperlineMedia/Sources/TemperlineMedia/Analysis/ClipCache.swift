// SPDX-License-Identifier: AGPL-3.0-only

import CryptoKit
import Foundation

public struct ClipCache: Sendable {
    public enum Kind: String, Sendable {
        case analysis
        case thumbnail
    }

    private let directory: URL
    private let build: String

    public init(directory: URL, build: String = ClipCache.currentBuild) {
        self.directory = directory
        self.build = build
    }

    public static var currentBuild: String {
        Bundle.main.executableURL.flatMap(stamp) ?? "unknown"
    }

    func load(_ kind: Kind, for source: URL) -> Data? {
        entry(kind, for: source).flatMap { try? Data(contentsOf: $0) }
    }

    func store(_ data: Data, for source: URL, kind: Kind) throws {
        guard let entry = entry(kind, for: source) else { return }
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        try data.write(to: entry, options: .atomic)
    }

    public func prune(keeping limit: Int = 4_000) {
        let key = URLResourceKey.contentModificationDateKey
        guard let entries = try? FileManager.default.contentsOfDirectory(
            at: directory, includingPropertiesForKeys: [key]), entries.count > limit
        else { return }
        let dated = entries.map { url in
            (url, (try? url.resourceValues(forKeys: [key]))?.contentModificationDate ?? .distantPast)
        }
        for (url, _) in dated.sorted(by: { $0.1 > $1.1 }).dropFirst(limit) {
            try? FileManager.default.removeItem(at: url)
        }
    }

    private func entry(_ kind: Kind, for source: URL) -> URL? {
        guard let stamp = Self.stamp(of: source) else { return nil }
        let identity = Data("\(source.standardizedFileURL.path)|\(stamp)|\(build)".utf8)
        let name = SHA256.hash(data: identity).map { String(format: "%02x", $0) }.joined()
        return directory.appendingPathComponent("\(name).\(kind.rawValue)")
    }

    private static func stamp(of url: URL) -> String? {
        guard let attributes = try? FileManager.default.attributesOfItem(atPath: url.path),
              let size = attributes[.size] as? Int,
              let modified = attributes[.modificationDate] as? Date
        else { return nil }
        return "\(size)|\(modified.timeIntervalSinceReferenceDate)"
    }
}

extension ClipCache {
    @concurrent
    public func analysis(for source: URL) async -> ClipAnalysis? {
        load(.analysis, for: source).flatMap { try? JSONDecoder().decode(ClipAnalysis.self, from: $0) }
    }

    @concurrent
    public func remember(_ analysis: ClipAnalysis, for source: URL) async throws {
        try store(JSONEncoder().encode(analysis), for: source, kind: .analysis)
    }

    @concurrent
    public func thumbnail(for source: URL) async -> Data? {
        if let cached = load(.thumbnail, for: source) { return cached }
        let made = try? await EngineWork.run(qos: .utility) { ThumbnailMaker.make(for: source) }
        guard let made = made.flatMap({ $0 }) else { return nil }
        try? store(made, for: source, kind: .thumbnail)
        return made
    }
}
