// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

public enum SourceLoss {
    public static func isReadFailure(_ error: any Error) -> Bool {
        error as? MediaError == .readFailed || error as? ConversionError == .sourceMissing
    }

    public static func isInside(_ source: URL, volume: URL) -> Bool {
        source.standardizedFileURL.path.hasPrefix(volume.standardizedFileURL.path + "/")
    }

    public static func isGone(_ source: URL, volume: URL) -> Bool {
        !FileManager.default.fileExists(atPath: volume.path) || !FileManager.default.fileExists(atPath: source.path)
    }
}
