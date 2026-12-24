// SPDX-License-Identifier: AGPL-3.0-only

public enum MediaError: Error, Sendable, Equatable {
    case notStandardDefinition
    case unreadable
    case readFailed
    case copyProtected
}
