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

public struct CardDetector: Sendable {
    public typealias VideoProbe = @Sendable (URL) -> Bool

    public let probe: VideoProbe

    public init(probe: @escaping VideoProbe) {
        self.probe = probe
    }

    public func detect(at volumeURL: URL) -> Card? {
        let folders = recordingFolders(on: volumeURL)
        guard !folders.isEmpty else { return nil }
        let recordings = folders.flatMap(mpegFiles(in:)).sorted { $0.path < $1.path }
        guard !recordings.isEmpty else { return nil }
        guard sampleFiles(from: recordings).contains(where: probe) else { return nil }
        guard let identity = VolumeIdentity(volumeURL: volumeURL) else { return nil }
        return Card(volumeURL: volumeURL, identity: identity, recordingFolders: folders)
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

    private func sampleFiles(from recordings: [URL]) -> [URL] {
        guard recordings.count > 1 else { return recordings }
        return [recordings[0], recordings[recordings.count - 1]]
    }
}
