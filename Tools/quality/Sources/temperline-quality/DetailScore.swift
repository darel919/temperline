// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineMedia
import TemperlineRust

enum DetailScore {
    private static let frames = 48

    private struct Variant {
        var name: String
        var detail: RustConfiguration.Detail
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
            let output = try render(woven, output: (size.width, size.height), variant: variant)
            let scores = Scores.measure(output, originals)
            print(String(
                format: "%@ %@  %.3f dB  flicker %.3f  edges %.3f", interlaced.lastPathComponent, variant.name,
                scores.peakSignalToNoise, scores.flicker, edgeRatio(output, originals)))
            if let dump {
                try Data(output.flatMap(\.samples)).write(to: dump.appending(path: "\(variant.name).gray"))
            }
        }
    }

    private static func render(
        _ pictures: [Picture], output: (width: Int, height: Int), variant: Variant
    ) throws -> [Plane] {
        guard let first = pictures.first else { return [] }
        let renderer = try Renderer(
            RustConfiguration(
                sourceWidth: first.luma.width, sourceHeight: first.luma.height, outputWidth: output.width,
                outputHeight: output.height, scan: .topFirst, detail: variant.detail, tenBit: false, draft: false,
                remaster: variant.remaster))
        var planes: [Plane] = []
        for (index, picture) in pictures.enumerated() {
            planes += try renderer.process(picture, index: index).map(lumaPlane)
        }
        return try planes + renderer.finish().map(lumaPlane)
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
