// SPDX-License-Identifier: AGPL-3.0-only

import CoreVideo
import Foundation

struct Plane {
    var width: Int
    var height: Int
    var samples: [UInt8]
}

struct Picture {
    var luma: Plane
    var cb: Plane
    var cr: Plane
}

enum ToolError: Error {
    case badInput(String)
    case noPictureBuffer
}

enum Y4M {
    static func read(_ url: URL, limit: Int) throws -> [Picture] {
        let data = try Data(contentsOf: url, options: .alwaysMapped)
        guard let headerEnd = data.firstIndex(of: 10),
            let header = String(data: data[data.startIndex..<headerEnd], encoding: .ascii),
            header.hasPrefix("YUV4MPEG2")
        else { throw ToolError.badInput(url.path) }
        let tokens = header.split(separator: " ")
        let value = { (key: Character) in tokens.first { $0.first == key }.flatMap { Int($0.dropFirst()) } }
        guard let width = value("W"), let height = value("H") else { throw ToolError.badInput(url.path) }
        var position = headerEnd + 1
        var pictures: [Picture] = []
        let size = width * height * 3 / 2
        while pictures.count < limit, let marker = data[position...].firstIndex(of: 10), marker + 1 + size <= data.endIndex {
            let bytes = [UInt8](data[(marker + 1)..<(marker + 1 + size)])
            pictures.append(picture(bytes, width: width, height: height))
            position = marker + 1 + size
        }
        return pictures
    }

    static func picture(_ bytes: [UInt8], width: Int, height: Int) -> Picture {
        let luma = width * height
        let chroma = luma / 4
        return Picture(
            luma: Plane(width: width, height: height, samples: Array(bytes[0..<luma])),
            cb: Plane(width: width / 2, height: height / 2, samples: Array(bytes[luma..<(luma + chroma)])),
            cr: Plane(width: width / 2, height: height / 2, samples: Array(bytes[(luma + chroma)..<(luma + 2 * chroma)])))
    }

    static func write(_ pictures: [Picture], to url: URL) throws {
        guard let first = pictures.first else { return }
        var data = Data("YUV4MPEG2 W\(first.luma.width) H\(first.luma.height) F25:1 It C420mpeg2\n".utf8)
        for picture in pictures {
            data.append(Data("FRAME\n".utf8))
            data.append(contentsOf: picture.luma.samples)
            data.append(contentsOf: picture.cb.samples)
            data.append(contentsOf: picture.cr.samples)
        }
        try data.write(to: url)
    }
}

func weave(_ top: Plane, _ bottom: Plane) -> Plane {
    var result = top
    for row in stride(from: 1, to: top.height, by: 2) {
        let range = (row * top.width)..<((row + 1) * top.width)
        result.samples.replaceSubrange(range, with: bottom.samples[range])
    }
    return result
}

func lumaPlane(of buffer: CVPixelBuffer) -> Plane {
    CVPixelBufferLockBaseAddress(buffer, .readOnly)
    defer { CVPixelBufferUnlockBaseAddress(buffer, .readOnly) }
    let width = CVPixelBufferGetWidthOfPlane(buffer, 0)
    let height = CVPixelBufferGetHeightOfPlane(buffer, 0)
    let stride = CVPixelBufferGetBytesPerRowOfPlane(buffer, 0)
    var samples = [UInt8](repeating: 0, count: width * height)
    if let base = CVPixelBufferGetBaseAddressOfPlane(buffer, 0) {
        samples.withUnsafeMutableBytes { target in
            guard let address = target.baseAddress else { return }
            for row in 0..<height { (address + row * width).copyMemory(from: base + row * stride, byteCount: width) }
        }
    }
    return Plane(width: width, height: height, samples: samples)
}

func chromaPlanes(of buffer: CVPixelBuffer) -> (cb: Plane, cr: Plane) {
    CVPixelBufferLockBaseAddress(buffer, .readOnly)
    defer { CVPixelBufferUnlockBaseAddress(buffer, .readOnly) }
    let width = CVPixelBufferGetWidthOfPlane(buffer, 1)
    let height = CVPixelBufferGetHeightOfPlane(buffer, 1)
    let stride = CVPixelBufferGetBytesPerRowOfPlane(buffer, 1)
    var cb = [UInt8](repeating: 0, count: width * height)
    var cr = cb
    if let base = CVPixelBufferGetBaseAddressOfPlane(buffer, 1) {
        let bytes = base.assumingMemoryBound(to: UInt8.self)
        for row in 0..<height {
            for column in 0..<width {
                cb[row * width + column] = bytes[row * stride + column * 2]
                cr[row * width + column] = bytes[row * stride + column * 2 + 1]
            }
        }
    }
    return (Plane(width: width, height: height, samples: cb), Plane(width: width, height: height, samples: cr))
}
