// SPDX-License-Identifier: AGPL-3.0-only

import CoreGraphics
import Foundation
import ImageIO
import TemperlineMPEG
import UniformTypeIdentifiers

enum ThumbnailMaker {
    static func make(for url: URL, maximumWidth: Int = 192) -> Data? {
        guard let file = try? MediaFile(url: url) else { return nil }
        var reader = file.video()
        guard let frame = try? reader.next() else { return nil }
        return png(from: frame, maximumWidth: maximumWidth)
    }

    static func png(from frame: VideoFrame, maximumWidth: Int) -> Data? {
        let luma = frame.luma
        guard luma.width > 0, luma.height > 0, !frame.cb.samples.isEmpty, !frame.cr.samples.isEmpty else {
            return nil
        }
        let scale = min(1, Double(maximumWidth) / Double(luma.width))
        let width = max(Int(Double(luma.width) * scale), 1)
        let height = max(Int(Double(luma.height) * scale), 1)
        var pixels = [UInt8](repeating: 0, count: width * height * 4)
        for y in 0..<height {
            let sourceY = min(y * luma.height / height, luma.height - 1)
            for x in 0..<width {
                let sourceX = min(x * luma.width / width, luma.width - 1)
                let lumaValue = Double(luma.samples[sourceY * luma.width + sourceX])
                let chromaX = min(sourceX / 2, frame.cb.width - 1)
                let chromaY = min(sourceY / 2, frame.cb.height - 1)
                let chromaIndex = chromaY * frame.cb.width + chromaX
                let cb = Double(frame.cb.samples[chromaIndex]) - 128
                let cr = Double(frame.cr.samples[chromaIndex]) - 128
                let bright = max(lumaValue - 16, 0) * 1.164
                let red = clamp(bright + 1.596 * cr)
                let green = clamp(bright - 0.392 * cb - 0.813 * cr)
                let blue = clamp(bright + 2.017 * cb)
                let index = (y * width + x) * 4
                pixels[index] = red
                pixels[index + 1] = green
                pixels[index + 2] = blue
                pixels[index + 3] = 255
            }
        }
        guard let image = pixels.withUnsafeMutableBytes({ image(from: $0, width: width, height: height) })
        else { return nil }
        let data = NSMutableData()
        guard let destination = CGImageDestinationCreateWithData(
            data, UTType.png.identifier as CFString, 1, nil)
        else { return nil }
        CGImageDestinationAddImage(destination, image, nil)
        guard CGImageDestinationFinalize(destination) else { return nil }
        return data as Data
    }

    private static func image(from pixels: UnsafeMutableRawBufferPointer, width: Int, height: Int) -> CGImage? {
        CGContext(
            data: pixels.baseAddress, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
            space: CGColorSpace(name: CGColorSpace.sRGB) ?? CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)?.makeImage()
    }

    private static func clamp(_ value: Double) -> UInt8 {
        UInt8(min(max(value.rounded(), 0), 255))
    }
}
