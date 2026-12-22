// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public struct FolderClip: Sendable, Hashable, Codable {
    public let url: URL
    public let relativePath: String

    public init(url: URL, relativePath: String) {
        self.url = url
        self.relativePath = relativePath
    }
}

public struct FolderScan: Sendable, Equatable {
    public let added: [FolderClip]
    public let alreadyConverted: [FolderClip]
    public let skipped: Int

    public init(added: [FolderClip] = [], alreadyConverted: [FolderClip] = [], skipped: Int = 0) {
        self.added = added
        self.alreadyConverted = alreadyConverted
        self.skipped = skipped
    }
}

public enum FolderScanner {
    public static let supportedExtensions: Set<String> = ["mpg", "mpeg", "vob", "mod", "m2p"]
    public static let outputExtensions: Set<String> = ["mp4", "mov"]

    public static func scan(input: URL, output: URL? = nil) throws -> FolderScan {
        let inputPath = input.standardizedFileURL.path
        let outputPath = output?.standardizedFileURL.path
        let keys: Set<URLResourceKey> = [.isRegularFileKey, .isDirectoryKey, .isSymbolicLinkKey]
        guard
            let enumerator = FileManager.default.enumerator(
                at: input,
                includingPropertiesForKeys: Array(keys),
                options: [.skipsHiddenFiles, .skipsPackageDescendants]
            )
        else { return FolderScan() }
        var seen = Set<String>()
        var added: [FolderClip] = []
        var converted: [FolderClip] = []
        var skipped = 0
        while let url = enumerator.nextObject() as? URL {
            guard let values = try? url.resourceValues(forKeys: keys) else { continue }
            let path = url.standardizedFileURL.path
            if let outputPath, isInside(path, root: outputPath) {
                if values.isDirectory == true { enumerator.skipDescendants() }
                continue
            }
            guard values.isRegularFile == true, values.isSymbolicLink != true else { continue }
            guard supportedExtensions.contains(url.pathExtension.lowercased()) else {
                skipped += 1
                continue
            }
            guard seen.insert(path).inserted else { continue }
            let clip = FolderClip(url: url, relativePath: relativePath(of: path, from: inputPath))
            if let output, isAlreadyConverted(clip, output: output) {
                converted.append(clip)
            } else {
                added.append(clip)
            }
        }
        added.sort { $0.relativePath < $1.relativePath }
        converted.sort { $0.relativePath < $1.relativePath }
        return FolderScan(added: added, alreadyConverted: converted, skipped: skipped)
    }

    public static func isAlreadyConverted(_ clip: FolderClip, output: URL) -> Bool {
        let directory = destinationDirectory(for: clip, in: output)
        guard let names = try? FileManager.default.contentsOfDirectory(atPath: directory.path) else {
            return false
        }
        let stem = clip.url.deletingPathExtension().lastPathComponent
        return names.contains { name in
            let url = URL(fileURLWithPath: name)
            guard outputExtensions.contains(url.pathExtension.lowercased()) else { return false }
            return matches(stem: stem, outputName: url.deletingPathExtension().lastPathComponent)
        }
    }

    public static func prepareDestination(
        for clip: FolderClip,
        in output: URL,
        fileExtension: String
    ) throws -> URL {
        let directory = destinationDirectory(for: clip, in: output)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        return OutputNaming.uniqueURL(for: clip.url, fileExtension: fileExtension, in: directory)
    }

    public static func destinationDirectory(for clip: FolderClip, in output: URL) -> URL {
        let relativeDirectory = (clip.relativePath as NSString).deletingLastPathComponent
        guard !relativeDirectory.isEmpty else { return output }
        return output.appendingPathComponent(relativeDirectory, isDirectory: true)
    }

    private static func matches(stem: String, outputName: String) -> Bool {
        if outputName.compare(stem, options: .caseInsensitive) == .orderedSame { return true }
        guard outputName.lowercased().hasPrefix(stem.lowercased() + " ") else { return false }
        let suffix = outputName.dropFirst(stem.count + 1)
        return Int(suffix) != nil
    }

    private static func isInside(_ path: String, root: String) -> Bool {
        path == root || path.hasPrefix(root.hasSuffix("/") ? root : root + "/")
    }

    private static func relativePath(of path: String, from root: String) -> String {
        guard path.hasPrefix(root) else { return (path as NSString).lastPathComponent }
        return String(path.dropFirst(root.count).drop(while: { $0 == "/" }))
    }
}
