// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public struct CardImporter: Sendable {
    public let hooks: CardImportHooks

    public init(hooks: CardImportHooks = CardImportHooks()) {
        self.hooks = hooks
    }

    public func copy(
        _ files: [CardInventory.File],
        from card: Card,
        to destination: URL,
        progress: (@Sendable (Int, Int) -> Void)? = nil
    ) throws -> CardImportSummary {
        try ensureDestination(destination)
        let unique = deduplicate(files)
        try checkCapacity(for: unique, at: destination)
        var summary = CardImportSummary()
        for (index, file) in unique.enumerated() {
            guard cardIsMounted(card) else {
                summary.interrupted = true
                break
            }
            do {
                summary.copied.append(try copyWithRetry(file, from: card, to: destination))
            } catch CardImportError.cardRemoved {
                summary.interrupted = true
                break
            } catch {
                summary.failed.append(FailedFile(source: file.url, reason: message(for: error)))
            }
            progress?(index + 1, unique.count)
        }
        return summary
    }

    private func copyWithRetry(
        _ file: CardInventory.File,
        from card: Card,
        to destination: URL
    ) throws -> CopiedFile {
        var lastError: Error = CardCopyError.writeFailed(name: file.name)
        for _ in 0..<2 {
            do {
                return try copyOnce(file, from: card, to: destination)
            } catch CardImportError.cardRemoved {
                throw CardImportError.cardRemoved
            } catch {
                lastError = error
                guard cardIsMounted(card) else { throw CardImportError.cardRemoved }
            }
        }
        throw lastError
    }

    private func copyOnce(
        _ file: CardInventory.File,
        from card: Card,
        to destination: URL
    ) throws -> CopiedFile {
        let preferredURL = destinationURL(for: file, in: destination)
        try FileManager.default.createDirectory(
            at: preferredURL.deletingLastPathComponent(),
            withIntermediateDirectories: true
        )
        let tempURL = TemporaryFile.url(for: preferredURL)
        defer { try? FileManager.default.removeItem(at: tempURL) }
        let sourceHash = try FileHash.sha256(reading: file.url, writingTo: tempURL)
        try hooks.afterCopyBeforeVerify?(tempURL)
        let readBack = try FileHash.sha256(of: tempURL)
        guard readBack == sourceHash else {
            throw CardCopyError.checksumMismatch(name: file.name)
        }
        try preserveDates(from: file.url, to: tempURL)
        if let existing = existingCopy(of: preferredURL, matching: sourceHash) {
            return CopiedFile(
                source: file.url,
                destination: existing,
                sha256: sourceHash,
                size: file.size,
                wasResumed: true
            )
        }
        let finalURL = OutputNaming.uniqueURL(
            for: preferredURL,
            fileExtension: preferredURL.pathExtension,
            in: preferredURL.deletingLastPathComponent()
        )
        try FileManager.default.moveItem(at: tempURL, to: finalURL)
        return CopiedFile(
            source: file.url,
            destination: finalURL,
            sha256: sourceHash,
            size: file.size,
            wasResumed: false
        )
    }

    private func preserveDates(from source: URL, to destination: URL) throws {
        let keys: Set<URLResourceKey> = [.contentModificationDateKey, .creationDateKey]
        let values = try source.resourceValues(forKeys: keys)
        var attributes: [FileAttributeKey: Any] = [:]
        if let modified = values.contentModificationDate { attributes[.modificationDate] = modified }
        if let created = values.creationDate { attributes[.creationDate] = created }
        if !attributes.isEmpty {
            try FileManager.default.setAttributes(attributes, ofItemAtPath: destination.path)
        }
    }

    private func ensureDestination(_ url: URL) throws {
        do {
            try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        } catch {
            throw CardImportError.destinationUnavailable(url)
        }
        guard FileManager.default.isWritableFile(atPath: url.path) else {
            throw CardImportError.destinationUnavailable(url)
        }
    }

    private func existingCopy(of preferredURL: URL, matching hash: String) -> URL? {
        let base = preferredURL.deletingPathExtension().lastPathComponent
        let directory = preferredURL.deletingLastPathComponent()
        var candidate = preferredURL
        var number = 2
        while FileManager.default.fileExists(atPath: candidate.path) {
            if (try? FileHash.sha256(of: candidate)) == hash { return candidate }
            candidate = OutputNaming.url(
                base: base, number: number, extension: preferredURL.pathExtension, in: directory)
            number += 1
        }
        return nil
    }

    private func checkCapacity(for files: [CardInventory.File], at destination: URL) throws {
        guard let capacity = hooks.availableCapacity(destination) else { return }
        let needed = files.reduce(Int64(0)) { $0 + $1.size }
        guard needed <= capacity else {
            let volume = VolumeIdentity(volumeURL: destination)?.name ?? destination.lastPathComponent
            throw CardImportError.notEnoughSpace(
                volume: volume,
                needed: needed,
                available: capacity
            )
        }
    }

    private func destinationURL(for file: CardInventory.File, in destination: URL) -> URL {
        let components = file.relativePath
            .split(separator: "/")
            .map(String.init)
            .filter { !$0.isEmpty && $0 != "." && $0 != ".." }
        guard !components.isEmpty else { return destination.appendingPathComponent(file.name) }
        return components.reduce(destination) { $0.appendingPathComponent($1) }
    }

    private func deduplicate(_ files: [CardInventory.File]) -> [CardInventory.File] {
        var seen = Set<String>()
        return files
            .sorted { $0.relativePath < $1.relativePath }
            .filter { seen.insert($0.url.standardizedFileURL.path).inserted }
    }

    private func cardIsMounted(_ card: Card) -> Bool {
        FileManager.default.fileExists(atPath: card.volumeURL.path)
    }

    private func message(for error: Error) -> String {
        (error as? LocalizedError)?.errorDescription ?? error.localizedDescription
    }
}
