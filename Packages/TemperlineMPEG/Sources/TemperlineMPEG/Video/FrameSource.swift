// SPDX-License-Identifier: AGPL-3.0-only

public protocol FrameSource {
    mutating func next() throws -> VideoFrame?
}
