// SPDX-License-Identifier: AGPL-3.0-only

import CoreVideo

public struct Histogram: Sendable, Equatable {
    public static let bins = 64
    private static let stride = 4

    public var luma = [Int](repeating: 0, count: bins)
    public var red = [Int](repeating: 0, count: bins)
    public var green = [Int](repeating: 0, count: bins)
    public var blue = [Int](repeating: 0, count: bins)

    public init() {}

    init(eightBitBiPlanar buffer: CVPixelBuffer) {
        CVPixelBufferLockBaseAddress(buffer, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(buffer, .readOnly) }
        guard let lumaBase = CVPixelBufferGetBaseAddressOfPlane(buffer, 0),
            let chromaBase = CVPixelBufferGetBaseAddressOfPlane(buffer, 1)
        else { return }
        let lumaStride = CVPixelBufferGetBytesPerRowOfPlane(buffer, 0)
        let chromaStride = CVPixelBufferGetBytesPerRowOfPlane(buffer, 1)
        let lumaBytes = lumaBase.assumingMemoryBound(to: UInt8.self)
        let chromaBytes = chromaBase.assumingMemoryBound(to: UInt8.self)
        for row in Swift.stride(from: 0, to: CVPixelBufferGetHeight(buffer), by: Self.stride) {
            for column in Swift.stride(from: 0, to: CVPixelBufferGetWidth(buffer), by: Self.stride) {
                let chroma = (row / 2) * chromaStride + (column / 2) * 2
                add(
                    luma: Float(lumaBytes[row * lumaStride + column]),
                    cb: Float(chromaBytes[chroma]) - 128, cr: Float(chromaBytes[chroma + 1]) - 128)
            }
        }
    }

    private mutating func add(luma value: Float, cb: Float, cr: Float) {
        let y = 1.164 * (value - 16)
        luma[Self.bin(y)] += 1
        red[Self.bin(y + 1.596 * cr)] += 1
        green[Self.bin(y - 0.392 * cb - 0.813 * cr)] += 1
        blue[Self.bin(y + 2.017 * cb)] += 1
    }

    private static func bin(_ value: Float) -> Int {
        Int(min(max(value, 0), 255)) * bins / 256
    }
}
