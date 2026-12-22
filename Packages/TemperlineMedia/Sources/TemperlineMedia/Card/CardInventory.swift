// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public struct CardInventory: Sendable, Equatable, Codable {
    public struct File: Sendable, Hashable, Codable {
        public let url: URL
        public let relativePath: String
        public let size: Int64
        public let modified: Date?

        public init(url: URL, relativePath: String, size: Int64, modified: Date?) {
            self.url = url
            self.relativePath = relativePath
            self.size = size
            self.modified = modified
        }

        public var name: String { url.lastPathComponent }
    }

    public var recordings: [File]
    public var photos: [File]
    public var otherFiles: [File]

    public init(recordings: [File] = [], photos: [File] = [], otherFiles: [File] = []) {
        self.recordings = recordings
        self.photos = photos
        self.otherFiles = otherFiles
    }

    public var allFiles: [File] { recordings + photos + otherFiles }
    public var totalSize: Int64 { allFiles.reduce(0) { $0 + $1.size } }
    public var isEmpty: Bool { allFiles.isEmpty }
}

public protocol CardInventoryScanning: Sendable {
    func scan(card: Card) throws -> CardInventory
}

public struct CardInventoryScanner: CardInventoryScanning {
    private static let videoExtensions: Set<String> = ["mpg", "mpeg", "vob", "mod", "m2p"]
    private static let photoExtensions: Set<String> = [
        "jpg", "jpeg", "png", "heic", "heif", "tif", "tiff", "bmp", "gif", "webp",
    ]
    private static let ignoredNames: Set<String> = [
        "System Volume Information", "$RECYCLE.BIN", ".Trashes", ".Spotlight-V100",
        ".fseventsd", ".TemporaryItems", ".DocumentRevisions-V100", ".DS_Store",
    ]

    public init() {}

    public func scan(card: Card) throws -> CardInventory {
        try scan(volumeAt: card.volumeURL)
    }

    public func scan(volumeAt volumeURL: URL) throws -> CardInventory {
        let keys: [URLResourceKey] = [
            .isRegularFileKey, .isSymbolicLinkKey, .fileSizeKey, .contentModificationDateKey,
        ]
        guard
            let enumerator = FileManager.default.enumerator(
                at: volumeURL,
                includingPropertiesForKeys: keys,
                options: [.skipsHiddenFiles, .skipsPackageDescendants]
            )
        else { return CardInventory() }
        var inventory = CardInventory()
        for case let url as URL in enumerator {
            guard !Self.isIgnored(url) else { continue }
            guard
                let values = try? url.resourceValues(forKeys: Set(keys)),
                values.isRegularFile == true,
                values.isSymbolicLink != true
            else { continue }
            let file = CardInventory.File(
                url: url,
                relativePath: Self.relativePath(of: url, from: volumeURL),
                size: Int64(values.fileSize ?? 0),
                modified: values.contentModificationDate
            )
            switch Self.classify(url) {
            case .recording: inventory.recordings.append(file)
            case .photo: inventory.photos.append(file)
            case .other: inventory.otherFiles.append(file)
            }
        }
        inventory.sort()
        return inventory
    }

    private static func isIgnored(_ url: URL) -> Bool {
        let name = url.lastPathComponent
        return name.hasPrefix("._") || ignoredNames.contains(name)
    }

    private enum Kind { case recording, photo, other }

    private static func classify(_ url: URL) -> Kind {
        let ext = url.pathExtension.lowercased()
        if videoExtensions.contains(ext) { return .recording }
        if photoExtensions.contains(ext) { return .photo }
        return .other
    }

    private static func relativePath(of url: URL, from root: URL) -> String {
        let rootPath = root.standardizedFileURL.path
        let path = url.standardizedFileURL.path
        guard path.hasPrefix(rootPath) else { return url.lastPathComponent }
        return String(path.dropFirst(rootPath.count).drop(while: { $0 == "/" }))
    }
}

extension CardInventory {
    mutating func sort() {
        recordings.sort { $0.relativePath < $1.relativePath }
        photos.sort { $0.relativePath < $1.relativePath }
        otherFiles.sort { $0.relativePath < $1.relativePath }
    }
}
