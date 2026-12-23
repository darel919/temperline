// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineEngine
import TemperlineMPEG

enum DetailScore {
    private static let frames = 48

    private struct Variant {
        var name: String
        var detail: DetailLevel
        var remaster: Bool
    }

    static func run(truth: URL, interlaced: URL, dump: URL?) throws {
        let originals = try Y4M.read(truth, limit: frames).map(\.luma)
        let woven = try Y4M.read(interlaced, limit: frames / 2)
        guard let size = originals.first else { throw ToolError.badInput(truth.path) }
        let variants = [
            Variant(name: "standard", detail: .natural, remaster: false),
            Variant(name: "remaster", detail: .natural, remaster: true),
            Variant(name: "standard-unsharpened", detail: .off, remaster: false),
            Variant(name: "remaster-unsharpened", detail: .off, remaster: true),
        ]
        for variant in variants {
            let output = try render(woven, output: Raster(width: size.width, height: size.height), variant: variant)
            let scores = Scores.measure(output, originals)
            print(String(
                format: "%@ %@  %.3f dB  flicker %.3f  edges %.3f", interlaced.lastPathComponent, variant.name,
                scores.peakSignalToNoise, scores.flicker, edgeRatio(output, originals)))
            if let dump {
                try Data(output.flatMap(\.samples)).write(to: dump.appending(path: "\(variant.name).gray"))
            }
        }
    }

    private static func render(_ pictures: [Picture], output: Raster, variant: Variant) throws -> [Plane] {
        guard let first = pictures.first else { return [] }
        let engine = try VideoEngine(
            context: MetalContext(),
            configuration: EngineConfiguration(
                source: Raster(width: first.luma.width, height: first.luma.height), output: output, scan: .topFirst,
                tenBit: false, detail: variant.detail, remaster: variant.remaster))
        var rendered: [RenderedFrame] = []
        var planes: [Plane] = []
        let drain = {
            for frame in rendered {
                try frame.wait()
                planes.append(lumaPlane(of: frame.pixelBuffer))
            }
            rendered = []
        }
        for (index, picture) in pictures.enumerated() {
            let frame = VideoFrame(
                luma: picture.luma, cb: picture.cb, cr: picture.cr, presentationTime: Rational(Int64(index), 25),
                topFieldFirst: true)
            rendered += try engine.process(frame, framePeriod: Rational(1, 25))
            try drain()
        }
        rendered += try engine.finish()
        try drain()
        return planes
    }

    private static func edgeRatio(_ output: [Plane], _ originals: [Plane]) -> Double {
        var ours = 0
        var theirs = 0
        for (plane, original) in zip(output, originals) {
            ours += gradient(plane)
            theirs += gradient(original)
        }
        return Double(ours) / Double(max(theirs, 1))
    }

    private static func gradient(_ plane: Plane) -> Int {
        var sum = 0
        for y in 0..<(plane.height - 1) {
            for x in 0..<(plane.width - 1) {
                let at = y * plane.width + x
                sum += abs(Int(plane.samples[at + 1]) - Int(plane.samples[at]))
                sum += abs(Int(plane.samples[at + plane.width]) - Int(plane.samples[at]))
            }
        }
        return sum
    }
}
