// SPDX-License-Identifier: AGPL-3.0-only

import CTemperline
import CoreVideo

public struct RustConfiguration: Sendable {
    public enum Scan: Sendable { case topFirst, bottomFirst, progressive }
    public enum Detail: Sendable { case off, natural, crisp }

    public var sourceWidth: Int
    public var sourceHeight: Int
    public var outputWidth: Int
    public var outputHeight: Int
    public var scan: Scan
    public var detail: Detail
    public var tenBit: Bool
    public var draft: Bool
    public var remaster: Bool

    public init(
        sourceWidth: Int, sourceHeight: Int, outputWidth: Int, outputHeight: Int, scan: Scan, detail: Detail,
        tenBit: Bool, draft: Bool, remaster: Bool
    ) {
        self.sourceWidth = sourceWidth
        self.sourceHeight = sourceHeight
        self.outputWidth = outputWidth
        self.outputHeight = outputHeight
        self.scan = scan
        self.detail = detail
        self.tenBit = tenBit
        self.draft = draft
        self.remaster = remaster
    }

    var raw: TlConfiguration {
        let scanCode = switch scan {
        case .topFirst: TL_SCAN_TOP_FIRST
        case .bottomFirst: TL_SCAN_BOTTOM_FIRST
        case .progressive: TL_SCAN_PROGRESSIVE
        }
        let detailCode = switch detail {
        case .off: TL_DETAIL_OFF
        case .natural: TL_DETAIL_NATURAL
        case .crisp: TL_DETAIL_CRISP
        }
        return TlConfiguration(
            source_width: sourceWidth, source_height: sourceHeight, output_width: outputWidth,
            output_height: outputHeight, scan: UInt32(scanCode), detail: UInt32(detailCode), ten_bit: tenBit,
            draft: draft, remaster: remaster)
    }
}

public struct RustTime: Sendable, Equatable {
    public var numerator: Int64
    public var denominator: Int64

    public init(numerator: Int64, denominator: Int64) {
        self.numerator = numerator
        self.denominator = denominator
    }

    init(_ raw: TlTime) {
        self.init(numerator: raw.numerator, denominator: raw.denominator)
    }

    var raw: TlTime { TlTime(numerator: numerator, denominator: denominator) }

    static let zero = RustTime(numerator: 0, denominator: 1)
}

public struct RustCorrection: Sendable {
    public var x: Float
    public var y: Float
    public var angle: Float
    public var zoom: Float

    public init(x: Float, y: Float, angle: Float, zoom: Float) {
        self.x = x
        self.y = y
        self.angle = angle
        self.zoom = zoom
    }
}

public typealias RustColourProvider = @Sendable (RustTime) -> [SIMD3<Float>]
public typealias RustCorrectionProvider = @Sendable (RustTime) -> RustCorrection?

private final class ColourBox: Sendable {
    let provider: RustColourProvider

    init(_ provider: @escaping RustColourProvider) {
        self.provider = provider
    }
}

private final class CorrectionBox: Sendable {
    let provider: RustCorrectionProvider

    init(_ provider: @escaping RustCorrectionProvider) {
        self.provider = provider
    }
}

public final class RustEngine {
    private let handle: OpaquePointer

    public init(_ configuration: RustConfiguration) throws {
        try RustFailure.checkVersion()
        var raw = configuration.raw
        var created: OpaquePointer?
        try RustFailure.check(tl_engine_create(&raw, &created))
        guard let created else { throw RustFailure(kind: .renderFailed, message: "no engine") }
        handle = created
    }

    deinit {
        tl_engine_destroy(handle)
    }

    public func setColour(_ provider: @escaping RustColourProvider) throws {
        let context = Unmanaged.passRetained(ColourBox(provider)).toOpaque()
        try RustFailure.check(tl_engine_set_colour(
            handle, context,
            { context, time, values, cells in
                guard let context, let values else { return false }
                let box = Unmanaged<ColourBox>.fromOpaque(context).takeUnretainedValue()
                let table = box.provider(RustTime(numerator: time.numerator, denominator: time.denominator))
                guard table.count == cells else { return false }
                for (index, value) in table.enumerated() {
                    values[index * 3] = value.x
                    values[index * 3 + 1] = value.y
                    values[index * 3 + 2] = value.z
                }
                return true
            },
            { context in
                guard let context else { return }
                Unmanaged<ColourBox>.fromOpaque(context).release()
            }))
    }

    public func setStabilisation(_ provider: @escaping RustCorrectionProvider) throws {
        let context = Unmanaged.passRetained(CorrectionBox(provider)).toOpaque()
        try RustFailure.check(tl_engine_set_stabilisation(
            handle, context,
            { context, time, found in
                guard let context, let found else { return false }
                let box = Unmanaged<CorrectionBox>.fromOpaque(context).takeUnretainedValue()
                let time = RustTime(numerator: time.numerator, denominator: time.denominator)
                guard let correction = box.provider(time) else { return false }
                found.pointee = TlCorrection(
                    x: correction.x, y: correction.y, angle: correction.angle, zoom: correction.zoom)
                return true
            },
            { context in
                guard let context else { return }
                Unmanaged<CorrectionBox>.fromOpaque(context).release()
            }))
    }

    public func setNoise(_ level: Float) throws {
        try RustFailure.check(tl_engine_set_noise(handle, level))
    }

    public func process(
        luma: [UInt8], cb: [UInt8], cr: [UInt8], width: Int, height: Int, time: RustTime, framePeriod: RustTime,
        limit: RustTime?
    ) throws {
        try withInput(luma: luma, cb: cb, cr: cr, width: width, height: height, time: time) { input in
            tl_engine_process(handle, input, framePeriod.raw, limit != nil, (limit ?? .zero).raw)
        }
    }

    public func renderOriginal(
        luma: [UInt8], cb: [UInt8], cr: [UInt8], width: Int, height: Int, time: RustTime
    ) throws {
        try withInput(luma: luma, cb: cb, cr: cr, width: width, height: height, time: time) { input in
            tl_engine_render_original(handle, input)
        }
    }

    public func finish(limit: RustTime?) throws {
        try RustFailure.check(tl_engine_finish(handle, limit != nil, (limit ?? .zero).raw))
    }

    public func reset() throws {
        try RustFailure.check(tl_engine_reset(handle))
    }

    public func renderLastAgain() throws {
        try RustFailure.check(tl_engine_render_last_again(handle))
    }

    public var frameCount: Int { tl_engine_frame_count(handle) }

    public func copyFrame(_ index: Int, into buffer: CVPixelBuffer) throws -> RustTime {
        try copyPlanes(into: buffer) { time, luma, lumaStride, chroma, chromaStride in
            tl_engine_copy_frame(handle, index, time, luma, lumaStride, chroma, chromaStride)
        }
    }

    private func withInput(
        luma: [UInt8], cb: [UInt8], cr: [UInt8], width: Int, height: Int, time: RustTime,
        _ body: (UnsafePointer<TlFrameInput>) -> Int32
    ) throws {
        let chromaCount = (width / 2) * (height / 2)
        guard luma.count == width * height, cb.count == chromaCount, cr.count == chromaCount else {
            throw RustFailure(kind: .renderFailed, message: "frame planes do not match the frame size")
        }
        let status = luma.withUnsafeBufferPointer { luma in
            cb.withUnsafeBufferPointer { cb in
                cr.withUnsafeBufferPointer { cr in
                    var input = TlFrameInput(
                        luma: luma.baseAddress, cb: cb.baseAddress, cr: cr.baseAddress, width: width,
                        height: height, time_numerator: time.numerator, time_denominator: time.denominator)
                    return body(&input)
                }
            }
        }
        try RustFailure.check(status)
    }
}

func copyPlanes(
    into buffer: CVPixelBuffer,
    _ copy: (UnsafeMutablePointer<TlTime>, UnsafeMutablePointer<UInt8>?, Int, UnsafeMutablePointer<UInt8>?, Int)
        -> Int32
) throws -> RustTime {
    guard CVPixelBufferLockBaseAddress(buffer, []) == kCVReturnSuccess else {
        throw RustFailure(kind: .allocationFailed, message: "cannot lock the picture buffer")
    }
    defer { CVPixelBufferUnlockBaseAddress(buffer, []) }
    var time = TlTime()
    let status = copy(
        &time,
        CVPixelBufferGetBaseAddressOfPlane(buffer, 0)?.assumingMemoryBound(to: UInt8.self),
        CVPixelBufferGetBytesPerRowOfPlane(buffer, 0),
        CVPixelBufferGetBaseAddressOfPlane(buffer, 1)?.assumingMemoryBound(to: UInt8.self),
        CVPixelBufferGetBytesPerRowOfPlane(buffer, 1))
    try RustFailure.check(status)
    return RustTime(numerator: time.numerator, denominator: time.denominator)
}
