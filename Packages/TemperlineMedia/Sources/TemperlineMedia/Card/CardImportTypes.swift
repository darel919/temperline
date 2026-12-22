// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public struct CopiedFile: Sendable, Equatable {
    public let source: URL
    public let destination: URL
    public let sha256: String
    public let size: Int64
    public let wasResumed: Bool

    public init(source: URL, destination: URL, sha256: String, size: Int64, wasResumed: Bool) {
        self.source = source
        self.destination = destination
        self.sha256 = sha256
        self.size = size
        self.wasResumed = wasResumed
    }
}

public struct FailedFile: Sendable, Equatable {
    public let source: URL
    public let reason: String

    public init(source: URL, reason: String) {
        self.source = source
        self.reason = reason
    }
}

public struct CardImportSummary: Sendable, Equatable {
    public var copied: [CopiedFile]
    public var failed: [FailedFile]
    public var interrupted: Bool

    public init(copied: [CopiedFile] = [], failed: [FailedFile] = [], interrupted: Bool = false) {
        self.copied = copied
        self.failed = failed
        self.interrupted = interrupted
    }

    public var isComplete: Bool { failed.isEmpty && !interrupted }
}

public enum CardImportError: Error, Equatable, LocalizedError {
    case destinationUnavailable(URL)
    case notEnoughSpace(volume: String, needed: Int64, available: Int64)
    case cardRemoved

    public var errorDescription: String? {
        switch self {
        case .destinationUnavailable(let url):
            return "The folder \(url.lastPathComponent) isn't available."
        case .notEnoughSpace(let volume, let needed, let available):
            return "There isn't enough space on \(volume). Free up \(DiskSpace.format(needed - available)), then resume."
        case .cardRemoved:
            return "Insert the card to continue."
        }
    }
}

public enum CardCopyError: Error, Equatable, LocalizedError {
    case checksumMismatch(name: String)
    case cannotCreateTemporaryFile(URL)
    case sourceUnavailable(name: String)
    case writeFailed(name: String)

    public var errorDescription: String? {
        switch self {
        case .checksumMismatch(let name):
            return "\(name) couldn't be copied: the copy didn't match the original."
        case .cannotCreateTemporaryFile:
            return "The copy couldn't be written."
        case .sourceUnavailable:
            return "The original file is no longer available."
        case .writeFailed(let name):
            return "\(name) couldn't be written."
        }
    }
}

public struct CardImportHooks: Sendable {
    public var afterCopyBeforeVerify: (@Sendable (URL) throws -> Void)?
    public var availableCapacity: @Sendable (URL) -> Int64?

    public init(
        afterCopyBeforeVerify: (@Sendable (URL) throws -> Void)? = nil,
        availableCapacity: @escaping @Sendable (URL) -> Int64? = { DiskSpace.available(at: $0) }
    ) {
        self.afterCopyBeforeVerify = afterCopyBeforeVerify
        self.availableCapacity = availableCapacity
    }
}
