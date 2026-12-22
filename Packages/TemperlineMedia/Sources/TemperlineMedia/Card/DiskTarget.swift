// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public struct DiskTarget: Sendable, Hashable, Codable {
    public let wholeDiskIdentifier: String
    public let volumeDeviceIdentifier: String
    public let volumeUUID: String?
    public let volumeName: String
    public let totalSize: Int64
    public let isInternal: Bool
    public let isRemovable: Bool
    public let isEjectable: Bool

    public init(
        wholeDiskIdentifier: String,
        volumeDeviceIdentifier: String,
        volumeUUID: String?,
        volumeName: String,
        totalSize: Int64,
        isInternal: Bool,
        isRemovable: Bool,
        isEjectable: Bool
    ) {
        self.wholeDiskIdentifier = wholeDiskIdentifier
        self.volumeDeviceIdentifier = volumeDeviceIdentifier
        self.volumeUUID = volumeUUID
        self.volumeName = volumeName
        self.totalSize = totalSize
        self.isInternal = isInternal
        self.isRemovable = isRemovable
        self.isEjectable = isEjectable
    }

    public var isExternal: Bool { !isInternal }
    public var isRemovableOrExternal: Bool { isRemovable || isExternal }
}

public protocol DiskLocating: Sendable {
    func disk(forMountedVolume url: URL) throws -> DiskTarget
}

public enum DiskLocationError: Error, Equatable, LocalizedError {
    case notMounted(URL)
    case invalidInfo(URL)

    public var errorDescription: String? {
        switch self {
        case .notMounted(let url):
            return "The card \(url.lastPathComponent) isn't mounted."
        case .invalidInfo(let url):
            return "The disk for \(url.lastPathComponent) couldn't be identified."
        }
    }
}
