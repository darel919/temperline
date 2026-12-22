// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public enum DiskSpaceError: Error, Equatable, LocalizedError {
    case notEnoughSpace(volume: String, needed: Int64, available: Int64)
    case unavailable(URL)

    public var errorDescription: String? {
        switch self {
        case .notEnoughSpace(let volume, let needed, let available):
            return "There isn't enough space on \(volume). Free up \(DiskSpace.format(needed - available)), then resume."
        case .unavailable(let url):
            return "The folder \(url.lastPathComponent) isn't available."
        }
    }
}

public enum DiskSpace {
    public static func available(at url: URL) -> Int64? {
        let keys: Set<URLResourceKey> = [
            .volumeAvailableCapacityForImportantUsageKey, .volumeAvailableCapacityKey,
        ]
        guard let values = try? url.resourceValues(forKeys: keys) else { return nil }
        if let important = values.volumeAvailableCapacityForImportantUsage { return important }
        if let capacity = values.volumeAvailableCapacity { return Int64(capacity) }
        return nil
    }

    public static func require(_ needed: Int64, at url: URL) throws {
        guard let available = available(at: url) else {
            throw DiskSpaceError.unavailable(url)
        }
        guard needed <= available else {
            let volume = VolumeIdentity(volumeURL: url)?.name ?? url.lastPathComponent
            throw DiskSpaceError.notEnoughSpace(
                volume: volume,
                needed: needed,
                available: available
            )
        }
    }

    public static func format(_ bytes: Int64) -> String {
        ByteCountFormatter.string(fromByteCount: max(bytes, 0), countStyle: .file)
    }
}
