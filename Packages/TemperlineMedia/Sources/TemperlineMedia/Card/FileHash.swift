// SPDX-License-Identifier: AGPL-3.0-only
import CryptoKit
import Foundation

public enum FileHash {
    public static let chunkSize = 1 << 20

    public static func sha256(of url: URL) throws -> String {
        let handle = try FileHandle(forReadingFrom: url)
        defer { try? handle.close() }
        var hasher = SHA256()
        while let data = try handle.read(upToCount: chunkSize), !data.isEmpty {
            hasher.update(data: data)
        }
        return hex(hasher.finalize())
    }

    public static func sha256(reading source: URL, writingTo destination: URL) throws -> String {
        guard FileManager.default.createFile(atPath: destination.path, contents: nil) else {
            throw CardCopyError.cannotCreateTemporaryFile(destination)
        }
        let input = try FileHandle(forReadingFrom: source)
        defer { try? input.close() }
        let output = try FileHandle(forWritingTo: destination)
        defer { try? output.close() }
        var hasher = SHA256()
        while let data = try input.read(upToCount: chunkSize), !data.isEmpty {
            hasher.update(data: data)
            try output.write(contentsOf: data)
        }
        try output.synchronize()
        return hex(hasher.finalize())
    }

    private static func hex(_ digest: SHA256.Digest) -> String {
        digest.map { String(format: "%02x", $0) }.joined()
    }
}
