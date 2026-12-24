// SPDX-License-Identifier: AGPL-3.0-only

import CoreGraphics
import Foundation
import TemperlineRust
import Vision

enum SceneRecognizer {
    private static let minimumConfidence: Float = 0.3

    static func hints(for frames: [RustProbeFrame]) -> RustSceneHints {
        var labels = Set<String>()
        var faceCount = 0
        var skin: [SIMD2<Float>] = []
        for frame in frames {
            autoreleasepool {
                guard let image = makeImage(frame) else { return }
                let handler = VNImageRequestHandler(cgImage: image)
                labels.formUnion(classes(handler))
                let faces = faces(handler)
                faceCount = max(faceCount, faces.count)
                skin += faces.compactMap { skinTint(frame, box: $0.boundingBox) }
            }
        }
        let tint = skin.isEmpty ? nil : skin.reduce(SIMD2<Float>.zero, +) / Float(skin.count)
        return RustSceneHints(labels: labels.sorted(), faceCount: faceCount, skinTint: tint)
    }

    private static func classes(_ handler: VNImageRequestHandler) -> [String] {
        let request = VNClassifyImageRequest()
        guard (try? handler.perform([request])) != nil else { return [] }
        return (request.results ?? []).filter { $0.confidence >= minimumConfidence }.map(\.identifier)
    }

    private static func faces(_ handler: VNImageRequestHandler) -> [VNFaceObservation] {
        let request = VNDetectFaceRectanglesRequest()
        guard (try? handler.perform([request])) != nil else { return [] }
        return request.results ?? []
    }

    private static func skinTint(_ frame: RustProbeFrame, box: CGRect) -> SIMD2<Float>? {
        let width = frame.width / 2
        let height = frame.height / 2
        let inner = box.insetBy(dx: box.width * 0.25, dy: box.height * 0.25)
        let columns = max(0, Int(inner.minX * Double(width)))..<min(width, Int(inner.maxX * Double(width)))
        let rows = max(0, Int((1 - inner.maxY) * Double(height)))..<min(height, Int((1 - inner.minY) * Double(height)))
        guard !columns.isEmpty, !rows.isEmpty else { return nil }
        var sum = SIMD2<Float>.zero
        for row in rows {
            for column in columns {
                let index = row * width + column
                sum += SIMD2(Float(frame.cb[index]) - 128, Float(frame.cr[index]) - 128) / 255
            }
        }
        return sum / Float(columns.count * rows.count)
    }

    private static func makeImage(_ frame: RustProbeFrame) -> CGImage? {
        let width = frame.width / 2
        let height = frame.height / 2
        var pixels = [UInt8](repeating: 255, count: width * height * 4)
        for row in 0..<height {
            for column in 0..<width {
                let chroma = row * width + column
                let luma = 1.164 * (Float(frame.luma[row * 2 * frame.width + column * 2]) - 16)
                let cb = Float(frame.cb[chroma]) - 128
                let cr = Float(frame.cr[chroma]) - 128
                let offset = chroma * 4
                pixels[offset] = UInt8(min(max(luma + 1.596 * cr, 0), 255))
                pixels[offset + 1] = UInt8(min(max(luma - 0.392 * cb - 0.813 * cr, 0), 255))
                pixels[offset + 2] = UInt8(min(max(luma + 2.017 * cb, 0), 255))
            }
        }
        guard let provider = CGDataProvider(data: Data(pixels) as CFData) else { return nil }
        return CGImage(
            width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: width * 4,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.noneSkipLast.rawValue),
            provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent)
    }
}
