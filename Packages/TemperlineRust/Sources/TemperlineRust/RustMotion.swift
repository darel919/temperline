// SPDX-License-Identifier: AGPL-3.0-only

import CTemperline
import Foundation

public final class RustMotion: Sendable {
    nonisolated(unsafe) let handle: OpaquePointer

    private init(_ handle: OpaquePointer) {
        self.handle = handle
    }

    deinit {
        tl_motion_destroy(handle)
    }

    public static func analyse(
        _ recording: RustRecording, analysis: RustAnalysis, clip: RustClipSettings, control: RustControl? = nil
    ) throws -> RustMotion {
        var clip = clip.raw
        var created: OpaquePointer?
        try RustFailure.check(tl_motion_analyse(recording.handle, analysis.handle, &clip, control?.handle, &created))
        guard let created else { throw RustFailure(kind: .renderFailed, message: "no motion analysis") }
        return RustMotion(created)
    }

    public convenience init(encoded: Data) throws {
        try RustFailure.checkVersion()
        var decoded: OpaquePointer?
        let status = encoded.withUnsafeBytes { bytes in
            tl_motion_decode(bytes.bindMemory(to: UInt8.self).baseAddress, bytes.count, &decoded)
        }
        try RustFailure.check(status)
        guard let decoded else { throw RustFailure(kind: .invalidArgument, message: "no motion analysis") }
        self.init(decoded)
    }

    public func encoded() -> Data {
        var data = Data(count: tl_motion_encode(handle, nil, 0))
        data.withUnsafeMutableBytes { bytes in
            _ = tl_motion_encode(handle, bytes.bindMemory(to: UInt8.self).baseAddress, bytes.count)
        }
        return data
    }
}
