// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public struct VolumeIdentity: Sendable, Hashable, Codable {
    public let uuid: String
    public let name: String

    public init(uuid: String, name: String) {
        self.uuid = uuid
        self.name = name
    }

    public init(reportedUUID: String?, name: String, capacity: Int64?, created: Date?) {
        let fallback = "no-uuid|\(capacity ?? 0)|\(created?.timeIntervalSince1970 ?? 0)"
        self.init(uuid: Self.usableUUID(reportedUUID) ?? fallback, name: name)
    }

    static func usableUUID(_ reported: String?) -> String? {
        guard let reported, reported.contains(where: { $0 != "0" && $0 != "-" }) else { return nil }
        return reported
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
        var volume = volume
        volume.removeAllCachedResourceValues()
        guard let values = try? volume.resourceValues(forKeys: keys) else { return nil }
        let capacity = values.volumeTotalCapacity.map(Int64.init)
        let name = values.volumeLocalizedName ?? values.volumeName ?? volume.lastPathComponent
        return VolumeFacts(
            identity: VolumeIdentity(
                reportedUUID: values.volumeUUIDString, name: name, capacity: capacity,
                created: creationDate(on: volume)),
            mountPoint: volume,
            isInternal: values.volumeIsInternal ?? true,
            isRemovable: values.volumeIsRemovable ?? false,
            isEjectable: values.volumeIsEjectable ?? false,
            totalCapacity: capacity
        )
    }

    private func creationDate(on volume: URL) -> Date? {
        let recordings = volume.appending(path: "MP_ROOT", directoryHint: .isDirectory)
        return [recordings, volume].lazy
            .compactMap { try? $0.resourceValues(forKeys: [.creationDateKey]).creationDate }
            .first
    }
}
