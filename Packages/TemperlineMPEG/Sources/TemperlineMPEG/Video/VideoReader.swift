// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

public protocol FrameSource {
    mutating func next() throws -> VideoFrame?
}

public struct VideoReader: FrameSource {
    private var stream: VideoElementaryStream
    private var decoder = VideoDecoder()
    private var origin: Int64?
    private var lastTicks: Int64?
    private var finished = false

    public init(url: URL) throws {
        self.init(data: try ProgramStream.open(url))
    }

    init(data: Data, startingAt position: Int = 0, origin: Int64? = nil) {
        stream = VideoElementaryStream(data: data, startingAt: position)
        self.origin = origin
    }

    public mutating func next() throws -> VideoFrame? {
        while true {
            if let (frame, pts) = decoder.takeFrame() { return timed(frame, pts: pts) }
            if finished { return nil }
            if let unit = try stream.next() {
                try decoder.consume(unit)
            } else {
                try decoder.flush()
                finished = true
            }
        }
    }

    private mutating func timed(_ frame: VideoFrame, pts: Int64?) -> VideoFrame {
        let rate = decoder.sequence.frameRate ?? Rational(25)
        let step = Timeline.ticksPerSecond * rate.denominator / rate.numerator
        let predicted = lastTicks.map { $0 + step }
        var ticks = predicted ?? pts ?? 0
        if let pts, let predicted, pts > predicted + step / 2 {
            ticks = pts
        }
        lastTicks = ticks
        let base = origin ?? ticks
        origin = base
        var timed = frame
        timed.presentationTime = Rational(ticks - base, Timeline.ticksPerSecond)
        return timed
    }
}
