// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import Testing

@testable import TemperlineMPEG

private let dvd = ["-target", "pal-dvd", "-flags", "+ilme+ildct"]

struct Difference {
    var largest = 0
    var peakSignalToNoise = 0.0
}

private func compare(_ frames: [VideoFrame], _ reference: [[UInt8]]) -> Difference {
    var largest = 0
    var squared = 0.0
    var count = 0
    for (frame, expected) in zip(frames, reference) {
        let actual = frame.luma.samples + frame.cb.samples + frame.cr.samples
        for (a, b) in zip(actual, expected) {
            let delta = abs(Int(a) - Int(b))
            largest = max(largest, delta)
            squared += Double(delta * delta)
        }
        count += expected.count
    }
    let error = squared / Double(max(count, 1))
    return Difference(largest: largest, peakSignalToNoise: error == 0 ? 99 : 10 * log10(255 * 255 / error))
}

@Suite(.enabled(if: Fixtures.available))
struct DecoderTests {
    @Test(arguments: [
        ("interlaced", dvd),
        ("alternate", dvd + ["-intra_vlc", "1", "-alternate_scan", "1", "-non_linear_quant", "1", "-qmax", "28", "-dc", "10"]),
        ("progressive-coded", ["-target", "pal-dvd"]),
    ])
    func matchesReferenceDecoder(name: String, encoder: [String]) throws {
        let url = try Fixtures.clip(name, encoder: encoder)
        let frames = try Fixtures.decodedFrames(url)
        let reference = try Fixtures.referenceFrames(url)
        #expect(frames.count == reference.count)
        #expect(frames.allSatisfy { !$0.isDamaged })
        #expect(compare(frames, reference).peakSignalToNoise >= 50)
    }

    @Test func intraPicturesStayWithinOneLevel() throws {
        let url = try Fixtures.clip(
            "intra", encoder: ["-c:v", "mpeg2video", "-g", "1", "-b:v", "8M", "-flags", "+ildct", "-f", "dvd"])
        let difference = compare(try Fixtures.decodedFrames(url), try Fixtures.referenceFrames(url))
        #expect(difference.largest <= 1)
    }

    @Test func probeReportsClipFacts() throws {
        let url = try Fixtures.clip("probe", encoder: dvd + ["-aspect", "16:9"])
        let info = try MediaFile(url: url).info
        #expect(info.raster == Raster(width: 720, height: 576))
        #expect(info.frameRate == Rational(25))
        #expect(info.shape == .sixteenByNine)
        #expect(info.scan == .topFirst)
        #expect(info.duration == Rational(2))
        #expect(info.audio == AudioInfo(codec: .ac3, sampleRate: 48000, channels: 2))
    }

    @Test(arguments: [("ac3", "ac3", 1), ("ac3", "ac3", 6), ("mp2", "mp2", 2)])
    func audioPacketsAreByteIdentical(codec: String, format: String, channels: Int) throws {
        let name = "audio-\(codec)-\(channels)"
        let url = try Fixtures.clip(name, encoder: dvd, audio: ["-ac", "\(channels)", "-c:a", codec, "-b:a", "192k"])
        let expected = Fixtures.directory.appending(path: "\(name).\(format)")
        try Fixtures.run(["-i", url.path, "-map", "0:a", "-c", "copy", "-f", format, expected.path])
        var reader = try MediaFile(url: url).audio()
        var bytes: [UInt8] = []
        var channelCounts = Set<Int>()
        while let packet = try reader.next() {
            bytes += packet.data
            channelCounts.insert(packet.info.channels)
        }
        #expect(bytes == Array(try Data(contentsOf: expected)))
        #expect(channelCounts == [channels])
    }

    @Test func damagedInputNeverCrashes() throws {
        let original = try Data(contentsOf: try Fixtures.clip("fuzz", encoder: dvd, seconds: 1))
        var generator = SystemRandomNumberGenerator()
        for round in 0..<60 {
            var damaged = [UInt8](original)
            for _ in 0..<(1 + round * 8) {
                damaged[Int.random(in: 0..<damaged.count, using: &generator)] ^= 1 << UInt8.random(in: 0..<8, using: &generator)
            }
            if round % 3 == 0 { damaged.removeLast(Int.random(in: 0..<damaged.count, using: &generator)) }
            let url = Fixtures.directory.appending(path: "fuzz-case.mpg")
            try Data(damaged).write(to: url)
            _ = try? MediaFile(url: url)
            _ = try? Fixtures.decodedFrames(url)
        }
    }
}
