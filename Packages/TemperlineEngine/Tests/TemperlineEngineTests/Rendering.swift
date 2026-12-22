// SPDX-License-Identifier: AGPL-3.0-only

import CoreVideo
import Foundation
import Testing
import TemperlineEngine
import TemperlineMPEG

struct OutputPicture: Equatable {
    var luma: [UInt8]
    var cb: [UInt8]
    var cr: [UInt8]
}

enum Rendering {
    static func configuration(
        source: Raster = Footage.pal, output: Raster? = nil, scan: ScanType = .topFirst,
        tenBit: Bool = false, detail: DetailLevel = .off
    ) -> EngineConfiguration {
        EngineConfiguration(source: source, output: output ?? source, scan: scan, tenBit: tenBit, detail: detail)
    }

    static func run(_ frames: [VideoFrame], _ configuration: EngineConfiguration) throws -> [RenderedFrame] {
        let engine = try VideoEngine(context: MetalContext(), configuration: configuration)
        var rendered: [RenderedFrame] = []
        for frame in frames {
            rendered += try engine.process(frame, framePeriod: Footage.framePeriod)
        }
        rendered += try engine.finish()
        for frame in rendered { try frame.wait() }
        return rendered
    }

    static func pictures(_ rendered: [RenderedFrame]) throws -> [OutputPicture] {
        try rendered.map(picture)
    }

    static func picture(of frame: RenderedFrame) throws -> OutputPicture {
        try frame.wait()
        let buffer = frame.pixelBuffer
        CVPixelBufferLockBaseAddress(buffer, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(buffer, .readOnly) }
        let luma = try bytes(buffer, plane: 0, bytesPerPixel: 1)
        let chroma = try bytes(buffer, plane: 1, bytesPerPixel: 2)
        return OutputPicture(
            luma: luma,
            cb: stride(from: 0, to: chroma.count, by: 2).map { chroma[$0] },
            cr: stride(from: 1, to: chroma.count, by: 2).map { chroma[$0] })
    }

    private static func bytes(_ buffer: CVPixelBuffer, plane: Int, bytesPerPixel: Int) throws -> [UInt8] {
        let rowBytes = CVPixelBufferGetWidthOfPlane(buffer, plane) * bytesPerPixel
        let height = CVPixelBufferGetHeightOfPlane(buffer, plane)
        let stride = CVPixelBufferGetBytesPerRowOfPlane(buffer, plane)
        let base = try #require(CVPixelBufferGetBaseAddressOfPlane(buffer, plane))
        var samples: [UInt8] = []
        samples.reserveCapacity(rowBytes * height)
        for row in 0..<height {
            samples.append(contentsOf: UnsafeRawBufferPointer(start: base + row * stride, count: rowBytes))
        }
        return samples
    }
}

enum Metrics {
    static func psnr(_ measured: [UInt8], _ reference: [UInt8]) -> Double {
        let squared = zip(measured, reference).reduce(0.0) { total, pair in
            let delta = Double(pair.0) - Double(pair.1)
            return total + delta * delta
        }
        let error = squared / Double(measured.count)
        return error == 0 ? .infinity : 10 * log10(255 * 255 / error)
    }

    static func mean(_ samples: [UInt8]) -> Double {
        samples.reduce(0.0) { $0 + Double($1) } / Double(samples.count)
    }
}
