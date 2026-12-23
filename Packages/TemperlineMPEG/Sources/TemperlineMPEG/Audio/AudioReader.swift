// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

public struct AudioPacket: Sendable {
    public var data: [UInt8]
    public var time: Rational
    public var samples: Int
    public var info: AudioInfo

    public var end: Rational {
        time + Rational(Int64(samples), Int64(info.sampleRate))
    }
}

public struct AudioReader {
    private var demuxer: ProgramStream
    private let origin: Int64
    private var stream: (id: UInt8, substream: UInt8)?
    private var buffer: [UInt8] = []
    private var marks: [(offset: Int, pts: Int64)] = []
    private var consumed = 0
    private var nextTime: Rational?
    private var ready: [AudioPacket] = []

    init(data: Data, startingAt position: Int = 0, origin: Int64) {
        demuxer = ProgramStream(data: data, startingAt: position)
        self.origin = origin
    }

    public mutating func next() throws -> AudioPacket? {
        while ready.isEmpty {
            guard let packet = try demuxer.next() else { return nil }
            try accept(packet)
        }
        return ready.removeFirst()
    }

    private mutating func accept(_ packet: PESPacket) throws {
        guard let codec = codec(of: packet) else { return }
        let data = demuxer.data
        var body = data[(data.startIndex + packet.payload.lowerBound)..<(data.startIndex + packet.payload.upperBound)]
        if codec == .lpcm {
            acceptPCM(Array(body), pts: packet.pts)
            return
        }
        if codec == .ac3 { body = body.dropFirst(4) }
        if let pts = packet.pts { marks.append((consumed + buffer.count, pts)) }
        buffer.append(contentsOf: body)
        split(codec)
    }

    private mutating func codec(of packet: PESPacket) -> AudioCodec? {
        let substream: UInt8
        let codec: AudioCodec
        if packet.streamID >= 0xC0 && packet.streamID <= 0xDF {
            substream = 0
            codec = .mpegLayer2
        } else if packet.streamID == 0xBD, !packet.payload.isEmpty {
            substream = demuxer.data[demuxer.data.startIndex + packet.payload.lowerBound]
            if substream >= 0x80 && substream <= 0x87 {
                codec = .ac3
            } else if substream >= 0xA0 && substream <= 0xA7 {
                codec = .lpcm
            } else {
                return nil
            }
        } else {
            return nil
        }
        if stream == nil { stream = (packet.streamID, substream) }
        return stream?.id == packet.streamID && stream?.substream == substream ? codec : nil
    }

    private mutating func split(_ codec: AudioCodec) {
        var start = 0
        while start < buffer.count {
            guard let header = AudioFrameHeader.parse(buffer[start...], codec: codec) else {
                if buffer.count - start < 8 { break }
                start += 1
                continue
            }
            guard start + header.bytes <= buffer.count else { break }
            emit(Array(buffer[start..<(start + header.bytes)]), header: header, offset: consumed + start)
            start += header.bytes
        }
        buffer.removeFirst(start)
        consumed += start
    }

    private mutating func emit(_ bytes: [UInt8], header: AudioFrameHeader, offset: Int) {
        var time = nextTime
        if let index = marks.lastIndex(where: { $0.offset <= offset }) {
            let stamped = Rational(marks[index].pts - origin, Timeline.ticksPerSecond)
            marks.removeSubrange(0...index)
            let drift = time.map { abs(($0 - stamped).seconds) } ?? 1
            if drift > 0.005 { time = stamped }
        }
        guard let start = time else { return }
        nextTime = start + Rational(Int64(header.samples), Int64(header.info.sampleRate))
        ready.append(AudioPacket(data: bytes, time: start, samples: header.samples, info: header.info))
    }

    private mutating func acceptPCM(_ body: [UInt8], pts: Int64?) {
        guard body.count > LinearPCM.headerBytes,
            let info = LinearPCM.info(body[0..<LinearPCM.headerBytes])
        else { return }
        buffer.append(contentsOf: body[LinearPCM.headerBytes...])
        let group = LinearPCM.groupBytes(info)
        let usable = buffer.count / group * group
        guard usable > 0 else { return }
        let output = LinearPCM.unpack(buffer[0..<usable], info: info)
        buffer.removeFirst(usable)
        let samples = output.count / (info.channels * (info.bitsPerSample == 16 ? 2 : 3))
        var time = nextTime
        if let pts {
            let stamped = Rational(pts - origin, Timeline.ticksPerSecond)
            if time.map({ abs(($0 - stamped).seconds) > 0.005 }) ?? true { time = stamped }
        }
        guard let start = time else { return }
        nextTime = start + Rational(Int64(samples), Int64(info.sampleRate))
        ready.append(AudioPacket(data: output, time: start, samples: samples, info: info))
    }
}
