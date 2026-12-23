// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public struct Card: Sendable, Hashable, Codable {
    public let volumeURL: URL
    public let identity: VolumeIdentity
    public let recordingFolders: [URL]

    public init(volumeURL: URL, identity: VolumeIdentity, recordingFolders: [URL]) {
        self.volumeURL = volumeURL
        self.identity = identity
        self.recordingFolders = recordingFolders
    }
}

public enum CardDetectionScope: String, Sendable, Codable, CaseIterable {
    case handycam
    case anyCard
}

public struct CardDetector: Sendable {
    public typealias VideoProbe = @Sendable (URL) -> Bool

    public let probe: VideoProbe

    private let scope: CardDetectionScope
    private let volumeInspector: any VolumeInspecting

    public init(
        scope: CardDetectionScope = .handycam,
        volumeInspector: any VolumeInspecting = FileSystemVolumeInspector(),
        probe: @escaping VideoProbe
    ) {
        self.scope = scope
        self.volumeInspector = volumeInspector
        self.probe = probe
    }

    public func detect(at volumeURL: URL) -> Card? {
        guard let facts = volumeInspector.facts(for: volumeURL) else { return nil }
        let recordings: [URL]
        let folders: [URL]
        switch scope {
        case .handycam:
            folders = recordingFolders(on: volumeURL)
            recordings = folders.flatMap(mpegFiles(in:)).sorted { $0.path < $1.path }
        case .anyCard:
            guard facts.isRemovable, !isVideoDisc(volumeURL) else { return nil }
            recordings = videoFiles(on: volumeURL)
            folders = Set(recordings.map { $0.deletingLastPathComponent() }).sorted { $0.path < $1.path }
        }
        guard sampleFiles(from: recordings).contains(where: probe) else { return nil }
        return Card(volumeURL: volumeURL, identity: facts.identity, recordingFolders: folders)
    }

    public func detect(in volumeURLs: [URL]) -> [Card] {
        var seen = Set<String>()
        var cards: [Card] = []
        for url in volumeURLs {
            let path = url.standardizedFileURL.path
            guard seen.insert(path).inserted else { continue }
            if let card = detect(at: url) { cards.append(card) }
        }
        return cards
    }

    public func connectedVolumes() -> [URL] {
        FileManager.default.mountedVolumeURLs(
            includingResourceValuesForKeys: nil,
            options: [.skipHiddenVolumes]
        ) ?? []
    }

    public func detectConnectedCards() -> [Card] {
        detect(in: connectedVolumes())
    }

    private func recordingFolders(on volumeURL: URL) -> [URL] {
        let root = volumeURL.appendingPathComponent("MP_ROOT", isDirectory: true)
        guard
            let entries = try? FileManager.default.contentsOfDirectory(
                at: root,
                includingPropertiesForKeys: [.isDirectoryKey],
                options: [.skipsHiddenFiles]
            )
        else { return [] }
        return entries
            .filter(isRecordingFolder)
            .sorted { $0.lastPathComponent < $1.lastPathComponent }
    }

    private func isRecordingFolder(_ url: URL) -> Bool {
        guard (try? url.resourceValues(forKeys: [.isDirectoryKey]))?.isDirectory == true else {
            return false
        }
        let name = url.lastPathComponent.uppercased()
        guard name.count == 8 else { return false }
        let characters = Array(name)
        guard characters[0..<3].allSatisfy(\.isNumber) else { return false }
        guard String(characters[3..<6]) == "PNV" else { return false }
        return characters[6..<8].allSatisfy(\.isNumber)
    }

    private func mpegFiles(in folder: URL) -> [URL] {
        guard
            let entries = try? FileManager.default.contentsOfDirectory(
                at: folder,
                includingPropertiesForKeys: [.isRegularFileKey],
                options: [.skipsHiddenFiles]
            )
        else { return [] }
        return entries.filter { $0.pathExtension.lowercased() == "mpg" }
    }

    private func isVideoDisc(_ volumeURL: URL) -> Bool {
        FileManager.default.fileExists(atPath: volumeURL.appending(path: "VIDEO_TS").path)
    }

    private func videoFiles(on volumeURL: URL) -> [URL] {
        let inventory = try? CardInventoryScanner().scan(volumeAt: volumeURL)
        return inventory?.recordings.map(\.url) ?? []
    }

    private func sampleFiles(from recordings: [URL]) -> [URL] {
        guard recordings.count > 1 else { return recordings }
        return [recordings[0], recordings[recordings.count - 1]]
    }
}
