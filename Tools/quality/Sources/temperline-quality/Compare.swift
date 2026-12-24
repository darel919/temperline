// SPDX-License-Identifier: AGPL-3.0-only

import CoreImage
import CoreVideo
import Foundation
import TemperlineMedia
import TemperlineRust

struct OutputSample {
    var luma: Plane
    var cb: Plane
    var cr: Plane
}

struct Noise {
    var colourFlicker: Double
    var colourGrain: Double
    var sharpness: Double
}

private struct Clip {
    var recording: RustRecording
    var analysis: ClipAnalysis
    var time: Double
}

enum Compare {
    private static let lead = 0.4
    private static let span = 0.4

    static func run(_ sources: [URL], into folder: URL) async throws {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        print("clip | colour flicker off > on | colour grain off > on | sharpness off > on")
        for source in sources {
            let analysis = try await ClipAnalyzer.analyse(source)
            let clip = Clip(
                recording: try RustRecording(urls: [source]), analysis: analysis,
                time: analysis.info.duration.seconds / 2)
            let name = source.deletingPathExtension().lastPathComponent
            let off = try render(clip, clean: false, picture: folder.appending(path: "\(name)-off.png"))
            let on = try render(clip, clean: true, picture: folder.appending(path: "\(name)-on.png"))
            let before = measure(off, maskedBy: off)
            let after = measure(on, maskedBy: off)
            print(String(
                format: "%@ | %.3f > %.3f | %.3f > %.3f | %.3f > %.3f", name, before.colourFlicker,
                after.colourFlicker, before.colourGrain, after.colourGrain, before.sharpness, after.sharpness))
        }
    }

    private static func render(_ clip: Clip, clean: Bool, picture: URL) throws -> [OutputSample] {
        let player = try RustPlayer(clip.recording)
        var settings = RustClipSettings()
        settings.remaster = clean
        _ = try player.configure(
            analysis: clip.analysis.engine, clip: settings,
            output: RustOutputSettings(size: .hd720, detail: .natural), fullQuality: true)
        try player.start(at: RustTime(numerator: Int64(max(clip.time - lead, 0) * 90_000), denominator: 90_000))
        var samples: [OutputSample] = []
        var more = true
        var passed = false
        while more, !passed {
            more = try player.step()
            for (index, frame) in try player.frames(.after).enumerated() {
                let time = Double(frame.time.numerator) / Double(frame.time.denominator)
                passed = time >= clip.time + span
                guard time >= clip.time, !passed else { continue }
                let buffer = try copy(player, index, width: frame.width, height: frame.height)
                if samples.isEmpty { try write(buffer, to: picture) }
                samples.append(sample(buffer))
            }
        }
        try player.stop()
        return samples
    }

    private static func copy(_ player: RustPlayer, _ index: Int, width: Int, height: Int) throws -> CVPixelBuffer {
        var buffer: CVPixelBuffer?
        CVPixelBufferCreate(nil, width, height, kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange, nil, &buffer)
        guard let buffer else { throw ToolError.noPictureBuffer }
        try player.copyFrame(.after, index, into: buffer)
        return buffer
    }

    private static func write(_ buffer: CVPixelBuffer, to url: URL) throws {
        guard let space = CGColorSpace(name: CGColorSpace.sRGB) else { throw ToolError.badInput(url.path) }
        try CIContext().writePNGRepresentation(
            of: CIImage(cvPixelBuffer: buffer), to: url, format: .RGBA8, colorSpace: space)
    }

    private static func sample(_ buffer: CVPixelBuffer) -> OutputSample {
        let luma = lumaPlane(of: buffer)
        let chroma = chromaPlanes(of: buffer)
        return OutputSample(luma: luma, cb: chroma.cb, cr: chroma.cr)
    }

    private static func measure(_ output: [OutputSample], maskedBy reference: [OutputSample]) -> Noise {
        var flicker = 0.0
        var still = 0
        var grain = 0.0
        var flat = 0
        var sharpness = 0.0
        var edges = 0
        for index in 1..<max(1, min(output.count, reference.count)) {
            let current = output[index]
            let previous = output[index - 1]
            let guide = reference[index].luma
            let earlier = reference[index - 1].luma
            let width = current.cb.width
            for y in 1..<(current.cb.height - 1) {
                for x in 1..<(width - 1) {
                    let at = y * width + x
                    let lumaAt = y * 2 * guide.width + x * 2
                    let moved = abs(Int(guide.samples[lumaAt]) - Int(earlier.samples[lumaAt]))
                    if moved <= 4 {
                        flicker += change(current.cb, previous.cb, at) + change(current.cr, previous.cr, at)
                        still += 2
                    }
                    let slope = abs(Int(guide.samples[lumaAt + 2]) - Int(guide.samples[lumaAt]))
                        + abs(Int(guide.samples[lumaAt + 2 * guide.width]) - Int(guide.samples[lumaAt]))
                    if slope <= 6 {
                        grain += deviation(current.cb, at) + deviation(current.cr, at)
                        flat += 2
                    }
                    sharpness += Double(
                        abs(Int(current.luma.samples[lumaAt + 1]) - Int(current.luma.samples[lumaAt])))
                    edges += 1
                }
            }
        }
        return Noise(
            colourFlicker: flicker / Double(max(still, 1)), colourGrain: grain / Double(max(flat, 1)),
            sharpness: sharpness / Double(max(edges, 1)))
    }

    private static func change(_ current: Plane, _ previous: Plane, _ index: Int) -> Double {
        Double(abs(Int(current.samples[index]) - Int(previous.samples[index])))
    }

    private static func deviation(_ plane: Plane, _ index: Int) -> Double {
        var sum = 0
        for row in -1...1 {
            for column in -1...1 { sum += Int(plane.samples[index + row * plane.width + column]) }
        }
        return abs(Double(plane.samples[index]) - Double(sum) / 9)
    }
}
