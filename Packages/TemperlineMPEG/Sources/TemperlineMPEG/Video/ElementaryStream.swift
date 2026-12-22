// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

struct StreamUnit {
    var code: UInt8
    var body: [UInt8]
    var pts: Int64?
}

struct VideoElementaryStream {
    private static let maximumUnitBytes = 1 << 21
    private var demuxer: ProgramStream
    private var buffer: [UInt8] = []
    private var head = 0
    private var scanned = 0
    private var absolute = 0
    private var marks: [(offset: Int, pts: Int64)] = []
    private var finished = false

    init(data: Data, startingAt position: Int = 0) {
        demuxer = ProgramStream(data: data, startingAt: position)
    }

    mutating func next() throws -> StreamUnit? {
        while true {
            guard let start = try startCode(from: head) else { return nil }
            let end = try startCode(from: start + 4)
            guard let end = end ?? (finished && buffer.count >= start + 4 ? buffer.count : nil) else {
                if finished { return nil }
                continue
            }
            let code = buffer[start + 3]
            let body = Array(buffer[(start + 4)..<end])
            let pts = code == 0 ? takeTimestamp(at: absolute + start) : nil
            head = end
            compact()
            return StreamUnit(code: code, body: body, pts: pts)
        }
    }

    private mutating func startCode(from position: Int) throws -> Int? {
        var index = max(position, position == head ? head : scanned)
        while true {
            while index + 3 < buffer.count {
                if buffer[index + 2] > 1 {
                    index += 3
                } else if buffer[index + 2] == 1, buffer[index] == 0, buffer[index + 1] == 0 {
                    return index
                } else {
                    index += 1
                }
            }
            scanned = index
            if buffer.count - position > Self.maximumUnitBytes { return index }
            guard try fill() else { return nil }
        }
    }

    private mutating func fill() throws -> Bool {
        while let packet = try demuxer.next() {
            guard packet.streamID == 0xE0 else { continue }
            if let pts = packet.pts { marks.append((absolute + buffer.count, pts)) }
            let data = demuxer.data
            buffer.append(contentsOf: data[(data.startIndex + packet.payload.lowerBound)..<(data.startIndex + packet.payload.upperBound)])
            return true
        }
        finished = true
        return false
    }

    private mutating func takeTimestamp(at offset: Int) -> Int64? {
        guard let index = marks.lastIndex(where: { $0.offset <= offset }) else { return nil }
        let pts = marks[index].pts
        marks.removeSubrange(0...index)
        return pts
    }

    private mutating func compact() {
        guard head > 1 << 18 else { return }
        buffer.removeFirst(head)
        absolute += head
        scanned = max(0, scanned - head)
        head = 0
    }
}
