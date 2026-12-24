// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineMedia
import TemperlineRust

@main
enum Command {
    static func main() async throws {
        let arguments = Array(CommandLine.arguments.dropFirst())
        guard let mode = arguments.first else {
            print("usage: temperline-quality score <60p.y4m>... | speed <60p.y4m> | convert <clip.mpg> <folder> [hevc|h264] | compare <folder> <clip.mpg>... | detail <truth.y4m> <interlaced.y4m> [folder] | bench <decode|filter|encode|job> <clip.mpg> <folder> [remaster|plain]")
            return
        }
        if mode == "convert", arguments.count > 2 {
            let format = arguments.count > 3 ? VideoFormat(rawValue: arguments[3]) ?? .hevc : .hevc
            return try await convert(URL(filePath: arguments[1]), into: URL(filePath: arguments[2]), format: format)
        }
        if mode == "compare", arguments.count > 2 {
            return try await Compare.run(arguments.dropFirst(2).map { URL(filePath: $0) }, into: URL(filePath: arguments[1]))
        }
        if mode == "detail", arguments.count > 2 {
            return try DetailScore.run(
                truth: URL(filePath: arguments[1]), interlaced: URL(filePath: arguments[2]),
                dump: arguments.count > 3 ? URL(filePath: arguments[3]) : nil)
        }
        if mode == "bench", arguments.count > 3, let stage = Bench.Stage(rawValue: arguments[1]) {
            return try await Bench.run(
                stage, clip: URL(filePath: arguments[2]), folder: URL(filePath: arguments[3]),
                remaster: arguments.count > 4 && arguments[4] == "remaster")
        }
        if mode == "speed", arguments.count > 1 { return try speed(URL(filePath: arguments[1])) }
        for path in arguments.dropFirst() {
            for bottomFirst in [false, true] {
                try score(URL(filePath: path), bottomFirst: bottomFirst)
            }
        }
    }

    static func convert(_ source: URL, into folder: URL, format: VideoFormat) async throws {
        var start = Date.now
        let analysis = try await ClipAnalyzer.analyse(source)
        print(String(format: "analysis %.2f s, %@", Date.now.timeIntervalSince(start), analysis.info.scan.rawValue))
        for change in analysis.changes(at: 0, amount: 100) {
            print(String(format: "colour: %@ %+.1f%%", String(describing: change.kind), change.percent))
        }
        start = .now
        let result = try await ConversionJob().run(
            ConversionRequest(
                sources: [source], outputDirectory: folder, settings: OutputSettings(format: format), analysis: analysis))
        let elapsed = Date.now.timeIntervalSince(start)
        print(String(format: "converted %d frames in %.2f s (%.0f fps) to %@", result.frames, elapsed,
            Double(result.frames) / elapsed, result.output.path))
    }

    static func interlace(_ originals: [Picture], bottomFirst: Bool) -> [Picture] {
        stride(from: 0, to: originals.count - 1, by: 2).map { index in
            let top = originals[index + (bottomFirst ? 1 : 0)]
            let bottom = originals[index + (bottomFirst ? 0 : 1)]
            return Picture(
                luma: weave(top.luma, bottom.luma), cb: weave(top.cb, bottom.cb), cr: weave(top.cr, bottom.cr))
        }
    }

    static func deinterlace(_ pictures: [Picture], bottomFirst: Bool) throws -> [Plane] {
        guard let first = pictures.first else { return [] }
        let renderer = try Renderer(
            RustConfiguration(
                sourceWidth: first.luma.width, sourceHeight: first.luma.height, outputWidth: first.luma.width,
                outputHeight: first.luma.height, scan: bottomFirst ? .bottomFirst : .topFirst, detail: .off,
                tenBit: false, draft: false, remaster: false))
        var planes: [Plane] = []
        for (index, picture) in pictures.enumerated() {
            planes += try renderer.process(picture, index: index).map(lumaPlane)
        }
        return try planes + renderer.finish().map(lumaPlane)
    }

    static func score(_ url: URL, bottomFirst: Bool) throws {
        let originals = try Y4M.read(url, limit: 64)
        let woven = interlace(originals, bottomFirst: bottomFirst)
        let truth = originals.map(\.luma)
        let ours = Scores.measure(try deinterlace(woven, bottomFirst: bottomFirst), truth)
        let bwdif = Scores.measure(try reference(woven, bottomFirst: bottomFirst), truth)
        let order = bottomFirst ? "BFF" : "TFF"
        print(String(
            format: "%@ %@  temperline %.2f dB flicker %.2f | bwdif %.2f dB flicker %.2f",
            url.lastPathComponent, order, ours.peakSignalToNoise, ours.flicker, bwdif.peakSignalToNoise, bwdif.flicker))
    }

    static func reference(_ pictures: [Picture], bottomFirst: Bool) throws -> [Plane] {
        let directory = FileManager.default.temporaryDirectory.appending(path: "temperline-quality-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let input = directory.appending(path: "in.y4m")
        let output = directory.appending(path: "out.y4m")
        try Y4M.write(pictures, to: input)
        let process = Process()
        process.executableURL = URL(filePath: "/usr/bin/env")
        process.arguments = [
            "ffmpeg", "-v", "error", "-nostdin", "-i", input.path,
            "-vf", "bwdif=mode=send_field:parity=\(bottomFirst ? "bff" : "tff"):deint=all",
            "-pix_fmt", "yuv420p", output.path,
        ]
        try process.run()
        process.waitUntilExit()
        return try Y4M.read(output, limit: pictures.count * 2).map(\.luma)
    }

    static func speed(_ url: URL) throws {
        let woven = interlace(try Y4M.read(url, limit: 64), bottomFirst: false)
        guard let first = woven.first else { return }
        let renderer = try Renderer(
            RustConfiguration(
                sourceWidth: first.luma.width, sourceHeight: first.luma.height, outputWidth: 1280, outputHeight: 720,
                scan: .topFirst, detail: .natural, tenBit: true, draft: false, remaster: false))
        let cycle = woven + woven.reversed()
        let start = Date.now
        var count = 0
        for index in 0..<200 {
            count += try renderer.process(cycle[index % cycle.count], index: index).count
        }
        count += try renderer.finish().count
        print(String(format: "engine: %.0f output frames per second", Double(count) / Date.now.timeIntervalSince(start)))
    }
}
