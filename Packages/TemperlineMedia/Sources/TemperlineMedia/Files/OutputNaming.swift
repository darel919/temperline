// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public enum OutputNaming {
    public typealias ExistenceCheck = @Sendable (URL) -> Bool

    public static func uniqueURL(
        for source: URL,
        fileExtension: String,
        in directory: URL,
        exists: ExistenceCheck = { FileManager.default.fileExists(atPath: $0.path) }
    ) -> URL {
        let base = source.deletingPathExtension().lastPathComponent
        let ext = normalized(fileExtension)
        var candidate = url(base: base, number: nil, extension: ext, in: directory)
        var number = 2
        while exists(candidate) {
            candidate = url(base: base, number: number, extension: ext, in: directory)
            number += 1
        }
        return candidate
    }

    public static func url(base: String, number: Int?, extension ext: String, in directory: URL) -> URL {
        let name = number.map { "\(base) \($0)" } ?? base
        let url = directory.appendingPathComponent(name)
        return ext.isEmpty ? url : url.appendingPathExtension(ext)
    }

    private static func normalized(_ ext: String) -> String {
        ext.hasPrefix(".") ? String(ext.dropFirst()) : ext
    }
}
