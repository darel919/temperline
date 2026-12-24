// SPDX-License-Identifier: AGPL-3.0-only

import CoreGraphics
import Foundation
import ImageIO
import TemperlineRust
import UniformTypeIdentifiers

enum ThumbnailMaker {
    static func make(for url: URL, maximumWidth: Int = 192) -> Data? {
        guard let thumbnail = try? RustRecording(urls: [url]).thumbnail(maximumWidth: maximumWidth) else { return nil }
        return png(from: thumbnail)
    }

    private static func png(from thumbnail: RustThumbnail) -> Data? {
        guard let provider = CGDataProvider(data: thumbnail.rgba as CFData),
            let image = CGImage(
                width: thumbnail.width, height: thumbnail.height, bitsPerComponent: 8, bitsPerPixel: 32,
                bytesPerRow: thumbnail.width * 4,
                space: CGColorSpace(name: CGColorSpace.sRGB) ?? CGColorSpaceCreateDeviceRGB(),
                bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue),
                provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent)
        else { return nil }
        let data = NSMutableData()
        guard let destination = CGImageDestinationCreateWithData(data, UTType.png.identifier as CFString, 1, nil)
        else { return nil }
        CGImageDestinationAddImage(destination, image, nil)
        guard CGImageDestinationFinalize(destination) else { return nil }
        return data as Data
    }
}
