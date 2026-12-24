// SPDX-License-Identifier: AGPL-3.0-only

import CTemperline
import Foundation

public struct RustPicture: Sendable {
    public var width: Int
    public var height: Int
    public var chromaWidth: Int
    public var chromaHeight: Int
    public var luma: [UInt8]
    public var cb: [UInt8]
    public var cr: [UInt8]
    public var timeNumerator: Int64
    public var timeDenominator: Int64
    public var topFieldFirst: Bool
    public var repeatFirstField: Bool
    public var isProgressive: Bool
    public var isDamaged: Bool
}

private final class DataBox: Sendable {
    let data: Data

    init(_ data: Data) {
        self.data = data
    }
}

public final class RustVideoReader {
    private let handle: OpaquePointer

    public init(data: Data, position: Int, origin: Int64?) throws {
        try RustFailure.checkVersion()
        var opened: OpaquePointer?
        let context = Unmanaged.passRetained(DataBox(data)).toOpaque()
        let status = tl_video_open(
            context, UInt64(data.count),
            { context, offset, target, count in
                guard let context, let target else { return 0 }
                let data = Unmanaged<DataBox>.fromOpaque(context).takeUnretainedValue().data
                guard offset < UInt64(data.count) else { return 0 }
                let start = data.startIndex + Int(offset)
                let length = min(count, data.endIndex - start)
                data.copyBytes(to: target, from: start..<start + length)
                return length
            },
            { context in
                guard let context else { return }
                Unmanaged<DataBox>.fromOpaque(context).release()
            },
            UInt64(max(position, 0)), origin != nil, origin ?? 0, &opened)
        try RustFailure.check(status)
        guard let opened else { throw RustFailure(kind: .unreadable, message: "no reader") }
        handle = opened
    }

    deinit {
        tl_video_close(handle)
    }

    public func next() throws -> RustPicture? {
        var info = TlVideoInfo()
        let status = tl_video_next(handle, &info)
        if status == TL_END { return nil }
        try RustFailure.check(status)
        let chromaCount = info.chroma_width * info.chroma_height
        var cr = [UInt8]()
        var cb = [UInt8]()
        var copied = TL_OK
        let luma = [UInt8](unsafeUninitializedCapacity: info.width * info.height) { luma, lumaCount in
            cb = [UInt8](unsafeUninitializedCapacity: chromaCount) { cbBytes, cbCount in
                cr = [UInt8](unsafeUninitializedCapacity: chromaCount) { crBytes, crCount in
                    copied = tl_video_copy(
                        handle, luma.baseAddress, luma.count, cbBytes.baseAddress, crBytes.baseAddress, chromaCount)
                    crCount = copied == TL_OK ? chromaCount : 0
                }
                cbCount = copied == TL_OK ? chromaCount : 0
            }
            lumaCount = copied == TL_OK ? luma.count : 0
        }
        try RustFailure.check(copied)
        return RustPicture(
            width: info.width, height: info.height, chromaWidth: info.chroma_width, chromaHeight: info.chroma_height,
            luma: luma, cb: cb, cr: cr, timeNumerator: info.time_numerator, timeDenominator: info.time_denominator,
            topFieldFirst: info.top_field_first, repeatFirstField: info.repeat_first_field,
            isProgressive: info.is_progressive, isDamaged: info.is_damaged)
    }
}
