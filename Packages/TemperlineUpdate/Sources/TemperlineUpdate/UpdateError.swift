// SPDX-License-Identifier: AGPL-3.0-only

public enum UpdateError: Error, Equatable {
    case feedUnavailable
    case untrustedManifest
    case downloadFailed
    case corruptArchive
    case invalidApplication
    case locationNotWritable
    case diskImageFailed
}
