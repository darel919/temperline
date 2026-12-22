// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import Testing

@testable import TemperlineMPEG

private let samples = ProcessInfo.processInfo.environment["TEMPERLINE_SAMPLES"]

@Suite(.enabled(if: Fixtures.available && samples != nil))
struct ExternalSampleTests {
    @Test(arguments: ["field.mpg", "ct3.mpg"])
    func conformanceSampleMatchesReferenceDecoder(name: String) throws {
        let source = URL(filePath: samples ?? "").appending(path: name)
        let url = Fixtures.directory.appending(path: name)
        try FileManager.default.copyItem(at: source, to: url)
        let frames = try Fixtures.decodedFrames(url)
        let raw = url.appendingPathExtension("yuv")
        try Fixtures.run(["-flags", "unaligned", "-idct", "auto", "-i", url.path, "-pix_fmt", "yuv420p", "-fps_mode", "passthrough", "-f", "rawvideo", raw.path])
        let reference = try Data(contentsOf: raw)
        let width = frames.first?.luma.width ?? 1
        let height = frames.first?.luma.height ?? 1
        let size = width * height * 3 / 2
        let count = reference.count / size
        var worst = 99.0
        let intact = frames.prefix(count).enumerated().filter { !$0.element.isDamaged }
        #expect(intact.count >= count - 1)
        for (index, frame) in intact {
            let actual = frame.luma.samples + frame.cb.samples + frame.cr.samples
            var squared = 0.0
            for offset in 0..<size {
                let delta = Double(actual[offset]) - Double(reference[index * size + offset])
                squared += delta * delta
            }
            if squared > 0 { worst = min(worst, 10 * log10(255 * 255 * Double(size) / squared)) }
        }
        print("\(name): decoded \(frames.count) of \(count), worst PSNR \(worst), damaged \(frames.filter(\.isDamaged).count)")
        #expect(frames.count >= count - 2)
        #expect(worst >= 40)
    }

    @Test func decodeSpeed() throws {
        let url = URL(filePath: samples ?? "").appending(path: "speed.mpg")
        let start = Date.now
        let frames = try Fixtures.decodedFrames(url).count
        print("decode speed: \(Double(frames) / Date.now.timeIntervalSince(start)) fps over \(frames) frames")
    }
}
