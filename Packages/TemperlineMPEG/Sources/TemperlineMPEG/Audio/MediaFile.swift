// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

public struct MediaFile: Sendable {
    public let url: URL
    public let info: ClipInfo
    private let data: Data
    private let origin: Int64
    private let lastTicks: Int64

    private static let probeBytes = 6 << 20

    public init(url: URL) throws {
        self.url = url
        data = try ProgramStream.open(url)
        var frames: [VideoFrame] = []
        var origin: Int64?
        var decoder = VideoDecoder()
        var stream = VideoElementaryStream(data: data.prefix(Self.probeBytes))
        var usesRepeat = false
        while frames.count < 12, let unit = try stream.next() {
            try decoder.consume(unit)
            while let (frame, pts) = decoder.takeFrame() {
                if origin == nil { origin = pts }
                usesRepeat = usesRepeat || frame.repeatFirstField
                frames.append(frame)
            }
        }
        if frames.count < 12 {
            try decoder.flush()
            while let (frame, pts) = decoder.takeFrame() {
                if origin == nil { origin = pts }
                frames.append(frame)
            }
        }
        guard let first = frames.first, let rate = decoder.sequence.frameRate else { throw MediaError.unreadable }
        self.origin = origin ?? 0
        lastTicks = try Self.lastTimestamp(data, after: self.origin)
        var audio = AudioReader(data: data.prefix(Self.probeBytes), origin: self.origin)
        let frameTicks = Timeline.ticksPerSecond * rate.denominator / rate.numerator
        let ticks = max(lastTicks - self.origin, 0) + frameTicks
        let count = (ticks + frameTicks / 2) / frameTicks
        let progressive = frames.allSatisfy(\.isProgressive) && decoder.sequence.isProgressive
        info = ClipInfo(
            raster: decoder.sequence.raster, frameRate: rate, shape: decoder.sequence.shape,
            scan: progressive ? .progressive : (first.topFieldFirst ? .topFirst : .bottomFirst),
            scanSource: .stream, duration: Rational(count) * Rational(rate.denominator, rate.numerator),
            audio: try audio.next()?.info, usesRepeatFirstField: usesRepeat)
    }

    private static func lastTimestamp(_ data: Data, after origin: Int64) throws -> Int64 {
        let tail = max(0, data.count - probeBytes)
        var last = try scan(data, from: tail)
        if tail > 0, last <= origin || clockRestarts(data) { last = try scan(data, from: 0) }
        return last
    }

    private static func clockRestarts(_ data: Data) -> Bool {
        var earlier = ProgramStream(data: data)
        var later = ProgramStream(data: data, startingAt: data.count / 2)
        let first = (try? earlier.nextVideoTimestamp()) ?? nil
        let middle = (try? later.nextVideoTimestamp()) ?? nil
        guard let first, let middle else { return false }
        return middle < first
    }

    private static func scan(_ data: Data, from position: Int) throws -> Int64 {
        var demuxer = ProgramStream(data: data, startingAt: position)
        var last: Int64 = 0
        while let packet = try demuxer.next() {
            if packet.streamID == 0xE0, let pts = packet.pts { last = max(last, pts) }
        }
        return last
    }

    public func video() -> VideoReader {
        VideoReader(data: data, origin: origin)
    }

    public func video(from time: Rational) -> VideoReader {
        VideoReader(data: data, startingAt: position(for: time), origin: origin)
    }

    public func audio(from time: Rational = .zero) -> AudioReader {
        AudioReader(data: data, startingAt: time == .zero ? 0 : position(for: time), origin: origin)
    }

    private func position(for time: Rational) -> Int {
        let total = info.duration.seconds
        guard total > 0 else { return 0 }
        let fraction = min(max((time.seconds - 1.5) / total, 0), 1)
        return Int(Double(data.count) * fraction)
    }
}
