// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public struct DiskUtilLocator: DiskLocating {
    public let executable: URL

    public init(executable: URL = URL(fileURLWithPath: "/usr/sbin/diskutil")) {
        self.executable = executable
    }

    public func disk(forMountedVolume url: URL) throws -> DiskTarget {
        guard FileManager.default.fileExists(atPath: url.path) else {
            throw DiskLocationError.notMounted(url)
        }
        let result = try SystemCommand.run(
            executable: executable,
            arguments: ["info", "-plist", url.path]
        )
        guard result.succeeded else { throw DiskLocationError.invalidInfo(url) }
        let data = Data(result.standardOutput.utf8)
        guard
            let plist = try PropertyListSerialization.propertyList(
                from: data,
                options: [],
                format: nil
            ) as? [String: Any]
        else { throw DiskLocationError.invalidInfo(url) }
        return try target(from: plist, mount: url)
    }

    private func target(from plist: [String: Any], mount: URL) throws -> DiskTarget {
        guard
            let volumeIdentifier = plist["DeviceIdentifier"] as? String,
            let wholeDisk = plist["ParentWholeDisk"] as? String
        else { throw DiskLocationError.invalidInfo(mount) }
        let size = (plist["TotalSize"] as? NSNumber)?.int64Value
            ?? (plist["Size"] as? NSNumber)?.int64Value
            ?? 0
        return DiskTarget(
            wholeDiskIdentifier: wholeDisk,
            volumeDeviceIdentifier: volumeIdentifier,
            volumeUUID: VolumeIdentity.usableUUID(plist["VolumeUUID"] as? String),
            volumeName: (plist["VolumeName"] as? String) ?? mount.lastPathComponent,
            totalSize: size,
            isInternal: (plist["Internal"] as? Bool) ?? true,
            isRemovable: (plist["RemovableMedia"] as? Bool) ?? false,
            isEjectable: (plist["Ejectable"] as? Bool) ?? false
        )
    }
}
