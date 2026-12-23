// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

public enum OutputLocation {
    public static func isReachable(_ folder: URL) -> Bool {
        FileManager.default.fileExists(atPath: folder.path) || isOnMountedVolume(folder)
    }

    public static func isOnMountedVolume(_ url: URL) -> Bool {
        let path = url.standardizedFileURL.path
        let mounts = (FileManager.default.mountedVolumeURLs(
            includingResourceValuesForKeys: nil, options: [.skipHiddenVolumes]) ?? [])
            .map { $0.standardizedFileURL.path }
            .filter { path == $0 || path.hasPrefix($0.hasSuffix("/") ? $0 : $0 + "/") }
        guard let closest = mounts.max(by: { $0.count < $1.count }) else { return false }
        return closest != "/" || !path.hasPrefix("/Volumes/")
    }
}
