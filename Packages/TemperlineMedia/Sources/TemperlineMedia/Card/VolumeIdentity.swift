// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public struct VolumeIdentity: Sendable, Hashable, Codable {
    public let uuid: String
    public let name: String

    public init(uuid: String, name: String) {
        self.uuid = uuid
        self.name = name
    }

    public init?(volumeURL: URL) {
        guard let facts = FileSystemVolumeInspector().facts(for: volumeURL) else { return nil }
        self = facts.identity
    }

    public func isSameVolume(as other: VolumeIdentity) -> Bool {
        uuid == other.uuid
    }
}

public struct VolumeFacts: Sendable, Hashable, Codable {
    public let identity: VolumeIdentity
    public let mountPoint: URL
    public let isInternal: Bool
    public let isRemovable: Bool
    public let isEjectable: Bool
    public let totalCapacity: Int64?

    public init(
        identity: VolumeIdentity,
        mountPoint: URL,
        isInternal: Bool,
        isRemovable: Bool,
        isEjectable: Bool,
        totalCapacity: Int64?
    ) {
        self.identity = identity
        self.mountPoint = mountPoint
        self.isInternal = isInternal
        self.isRemovable = isRemovable
        self.isEjectable = isEjectable
        self.totalCapacity = totalCapacity
    }

    public var isExternal: Bool { !isInternal }
}

public protocol VolumeInspecting: Sendable {
    func facts(for volume: URL) -> VolumeFacts?
}

public struct FileSystemVolumeInspector: VolumeInspecting {
    public init() {}

    public func facts(for volume: URL) -> VolumeFacts? {
        let keys: Set<URLResourceKey> = [
            .volumeUUIDStringKey, .volumeLocalizedNameKey, .volumeNameKey,
            .volumeIsInternalKey, .volumeIsRemovableKey, .volumeIsEjectableKey,
            .volumeTotalCapacityKey,
        ]
        guard
            let values = try? volume.resourceValues(forKeys: keys),
            let uuid = values.volumeUUIDString
        else { return nil }
        let name = values.volumeLocalizedName ?? values.volumeName ?? volume.lastPathComponent
        return VolumeFacts(
            identity: VolumeIdentity(uuid: uuid, name: name),
            mountPoint: volume,
            isInternal: values.volumeIsInternal ?? true,
            isRemovable: values.volumeIsRemovable ?? false,
            isEjectable: values.volumeIsEjectable ?? false,
            totalCapacity: values.volumeTotalCapacity.map(Int64.init)
        )
    }
}
