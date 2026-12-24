// SPDX-License-Identifier: AGPL-3.0-only

import CTemperline

public struct RustFailure: Error, Sendable {
    public enum Kind: Sendable, Equatable {
        case notStandardDefinition
        case unreadable
        case copyProtected
        case allocationFailed
        case renderFailed
        case unsupportedConfiguration
        case invalidArgument
        case mismatchedParts
        case unsupportedFilmCadence
        case noFrames
        case cancelled
        case verificationFailed
        case writeFailed
        case diskFull
        case readFailed
        case encodeFailed
        case outputExists
    }

    public let kind: Kind
    public let message: String

    init(status: Int32) {
        kind = switch status {
        case TL_NOT_STANDARD_DEFINITION: .notStandardDefinition
        case TL_UNREADABLE: .unreadable
        case TL_COPY_PROTECTED: .copyProtected
        case TL_ALLOCATION_FAILED: .allocationFailed
        case TL_UNSUPPORTED_CONFIGURATION: .unsupportedConfiguration
        case TL_INVALID_ARGUMENT: .invalidArgument
        case TL_MISMATCHED_PARTS: .mismatchedParts
        case TL_UNSUPPORTED_FILM_CADENCE: .unsupportedFilmCadence
        case TL_NO_FRAMES: .noFrames
        case TL_CANCELLED: .cancelled
        case TL_VERIFICATION_FAILED: .verificationFailed
        case TL_WRITE_FAILED: .writeFailed
        case TL_DISK_FULL: .diskFull
        case TL_READ_FAILED: .readFailed
        case TL_ENCODE_FAILED: .encodeFailed
        case TL_OUTPUT_EXISTS: .outputExists
        default: .renderFailed
        }
        message = tl_last_error_message().map { String(cString: $0) } ?? ""
    }

    init(kind: Kind, message: String) {
        self.kind = kind
        self.message = message
    }

    static func check(_ status: Int32) throws {
        guard status == TL_OK else { throw RustFailure(status: status) }
    }

    static func checkVersion() throws {
        guard tl_abi_version() == UInt32(TL_ABI_VERSION) else {
            throw RustFailure(kind: .renderFailed, message: "engine version mismatch")
        }
    }
}
