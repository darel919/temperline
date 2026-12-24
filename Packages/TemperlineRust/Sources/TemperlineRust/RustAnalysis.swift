// SPDX-License-Identifier: AGPL-3.0-only

import CTemperline
import Foundation

public struct RustProbeFrame: Sendable {
    public var width: Int
    public var height: Int
    public var luma: [UInt8]
    public var cb: [UInt8]
    public var cr: [UInt8]

    init?(_ input: TlFrameInput) {
        guard let luma = input.luma, let cb = input.cb, let cr = input.cr else { return nil }
        width = input.width
        height = input.height
        let chroma = (input.width / 2) * (input.height / 2)
        self.luma = Array(UnsafeBufferPointer(start: luma, count: input.width * input.height))
        self.cb = Array(UnsafeBufferPointer(start: cb, count: chroma))
        self.cr = Array(UnsafeBufferPointer(start: cr, count: chroma))
    }
}

public struct RustSceneHints: Sendable {
    public var labels: [String]
    public var faceCount: Int
    public var skinTint: SIMD2<Float>?

    public init(labels: [String] = [], faceCount: Int = 0, skinTint: SIMD2<Float>? = nil) {
        self.labels = labels
        self.faceCount = faceCount
        self.skinTint = skinTint
    }
}

public struct RustColourChange: Sendable, Equatable {
    public enum Kind: Sendable, CaseIterable {
        case blacks, highlights, shadows, contrast, colour, warmth, greenTint, magentaTint
    }

    public var kind: Kind
    public var percent: Double
}

private final class HintBox {
    let provider: ([RustProbeFrame]) -> RustSceneHints

    init(_ provider: @escaping ([RustProbeFrame]) -> RustSceneHints) {
        self.provider = provider
    }
}

public final class RustAnalysis: Sendable {
    nonisolated(unsafe) let handle: OpaquePointer

    private init(_ handle: OpaquePointer) {
        self.handle = handle
    }

    deinit {
        tl_analysis_destroy(handle)
    }

    public static func analyse(
        _ recording: RustRecording, control: RustControl? = nil,
        hints: @escaping ([RustProbeFrame]) -> RustSceneHints = { _ in RustSceneHints() }
    ) throws -> RustAnalysis {
        let box = HintBox(hints)
        var created: OpaquePointer?
        let status = withExtendedLifetime(box) {
            tl_analyse(
                recording.handle, control?.handle, Unmanaged.passUnretained(box).toOpaque(),
                { context, inputs, count, found in
                    guard let context, let inputs, let found else { return }
                    let box = Unmanaged<HintBox>.fromOpaque(context).takeUnretainedValue()
                    let frames = UnsafeBufferPointer(start: inputs, count: count).compactMap(RustProbeFrame.init)
                    let hints = box.provider(frames)
                    for label in hints.labels {
                        _ = label.withCString { tl_scene_hints_add_label(found, $0) }
                    }
                    let tint = hints.skinTint ?? .zero
                    _ = tl_scene_hints_set_faces(found, hints.faceCount, hints.skinTint != nil, tint.x, tint.y)
                }, &created)
        }
        try RustFailure.check(status)
        guard let created else { throw RustFailure(kind: .renderFailed, message: "no analysis") }
        return RustAnalysis(created)
    }

    public convenience init(encoded: Data) throws {
        try RustFailure.checkVersion()
        var decoded: OpaquePointer?
        let status = encoded.withUnsafeBytes { bytes in
            tl_analysis_decode(bytes.bindMemory(to: UInt8.self).baseAddress, bytes.count, &decoded)
        }
        try RustFailure.check(status)
        guard let decoded else { throw RustFailure(kind: .invalidArgument, message: "no analysis") }
        self.init(decoded)
    }

    public func encoded() -> Data {
        var data = Data(count: tl_analysis_encode(handle, nil, 0))
        data.withUnsafeMutableBytes { bytes in
            _ = tl_analysis_encode(handle, bytes.bindMemory(to: UInt8.self).baseAddress, bytes.count)
        }
        return data
    }

    public func info() throws -> (clip: RustClipInfo, fieldOrderConfidence: Double) {
        var info = TlClipInfo()
        var confidence = 0.0
        try RustFailure.check(tl_analysis_info(handle, &info, &confidence))
        return (RustClipInfo(info), confidence)
    }

    public var reason: UInt32 { tl_analysis_reason(handle) }

    public func changes(at seconds: Double, amount: Double) -> [RustColourChange] {
        var changes = [TlColourChange](repeating: TlColourChange(), count: Int(TL_CHANGES_MAXIMUM))
        let count = tl_analysis_changes(handle, seconds, amount, &changes, changes.count)
        let kinds = RustColourChange.Kind.allCases
        return changes.prefix(count).compactMap { change in
            let index = Int(change.kind)
            return kinds.indices.contains(index)
                ? RustColourChange(kind: kinds[index], percent: change.percent) : nil
        }
    }

    public func outputSize(clip: RustClipSettings, output: RustOutputSettings) throws -> (width: Int, height: Int) {
        var (clip, output) = (clip.raw, output.raw)
        var (width, height) = (0, 0)
        try RustFailure.check(tl_output_size(handle, &clip, &output, &width, &height))
        return (width, height)
    }
}
