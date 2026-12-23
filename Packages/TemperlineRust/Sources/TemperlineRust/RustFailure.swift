// SPDX-License-Identifier: AGPL-3.0-only

import CTemperline

public struct RustFailure: Error, Sendable {
    public enum Kind: Sendable {
        case notStandardDefinition
        case unreadable
        case copyProtected
        case allocationFailed
        case renderFailed
    }

    public let kind: Kind
    public let message: String

    init(status: Int32) {
        kind = switch status {
        case TL_NOT_STANDARD_DEFINITION: .notStandardDefinition
        case TL_UNREADABLE: .unreadable
        case TL_COPY_PROTECTED: .copyProtected
        case TL_ALLOCATION_FAILED: .allocationFailed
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
