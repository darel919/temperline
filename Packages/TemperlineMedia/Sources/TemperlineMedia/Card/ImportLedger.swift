// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public struct ImportedRecording: Sendable, Hashable, Codable {
    public let cardUUID: String
    public let name: String
    public let size: Int64
    public let date: Date

    public init(cardUUID: String, name: String, size: Int64, date: Date) {
        self.cardUUID = cardUUID
        self.name = name
        self.size = size
        self.date = date
    }
}

public struct ImportLedger: Sendable, Equatable, Codable {
    public private(set) var entries: [ImportedRecording]

    public init(entries: [ImportedRecording] = []) {
        self.entries = entries
    }

    public func contains(_ file: CardInventory.File, on card: VolumeIdentity) -> Bool {
        let entry = Self.entry(for: file, on: card)
        return entries.contains(entry)
    }

    public func newFiles(
        from files: [CardInventory.File],
        on card: VolumeIdentity
    ) -> [CardInventory.File] {
        files.filter { !contains($0, on: card) }
    }

    public mutating func record(_ file: CardInventory.File, on card: VolumeIdentity) {
        let entry = Self.entry(for: file, on: card)
        guard !entries.contains(entry) else { return }
        entries.append(entry)
    }

    public mutating func record(_ files: [CardInventory.File], on card: VolumeIdentity) {
        for file in files { record(file, on: card) }
    }

    public func save(to url: URL) throws {
        try FileManager.default.createDirectory(
            at: url.deletingLastPathComponent(),
            withIntermediateDirectories: true
        )
        try PropertyListEncoder().encode(self).write(to: url, options: .atomic)
    }

    public static func load(from url: URL) throws -> ImportLedger {
        guard FileManager.default.fileExists(atPath: url.path) else { return ImportLedger() }
        return try PropertyListDecoder().decode(ImportLedger.self, from: Data(contentsOf: url))
    }

    private static func entry(for file: CardInventory.File, on card: VolumeIdentity) -> ImportedRecording {
        ImportedRecording(
            cardUUID: card.uuid,
            name: file.name,
            size: file.size,
            date: file.modified ?? .distantPast
        )
    }
}
