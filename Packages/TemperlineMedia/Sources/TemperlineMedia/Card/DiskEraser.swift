// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public struct CardFormat: Sendable, Hashable, Codable {
    public let fileSystem: String
    public let volumeName: String

    public init(fileSystem: String = "MS-DOS", volumeName: String = "NO NAME") {
        self.fileSystem = fileSystem
        self.volumeName = volumeName
    }
}

public protocol DiskEraser: Sendable {
    func erase(_ target: DiskTarget, format: CardFormat) async throws
}

public enum DiskEraseError: Error, Equatable, LocalizedError {
    case refusedInternalDrive
    case commandFailed(status: Int32, message: String)
    case toolMissing(URL)

    public var errorDescription: String? {
        switch self {
        case .refusedInternalDrive:
            return "This is an internal drive, so it can't be formatted."
        case .commandFailed(_, let message):
            let detail = message.trimmingCharacters(in: .whitespacesAndNewlines)
            return detail.isEmpty ? "The card couldn't be formatted." : "The card couldn't be formatted: \(detail)"
        case .toolMissing(let url):
            return "The tool \(url.lastPathComponent) is missing."
        }
    }
}

public struct DiskUtilEraser: DiskEraser {
    public let executable: URL

    public init(executable: URL = URL(fileURLWithPath: "/usr/sbin/diskutil")) {
        self.executable = executable
    }

    public func erase(_ target: DiskTarget, format: CardFormat) async throws {
        guard !target.isInternal else { throw DiskEraseError.refusedInternalDrive }
        guard FileManager.default.isExecutableFile(atPath: executable.path) else {
            throw DiskEraseError.toolMissing(executable)
        }
        let result = try SystemCommand.run(
            executable: executable,
            arguments: [
                "eraseVolume", format.fileSystem, format.volumeName,
                target.volumeDeviceIdentifier,
            ]
        )
        guard result.succeeded else {
            let message = result.standardError.isEmpty ? result.standardOutput : result.standardError
            throw DiskEraseError.commandFailed(status: result.status, message: message)
        }
    }
}
