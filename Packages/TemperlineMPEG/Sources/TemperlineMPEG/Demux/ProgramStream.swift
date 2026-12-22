// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

struct PESPacket {
    var streamID: UInt8
    var pts: Int64?
    var dts: Int64?
    var payload: Range<Int>
    var offset: Int
}

struct ProgramStream {
    let data: Data
    private(set) var position: Int
    private var timeline = Timeline()

    init(data: Data, startingAt position: Int = 0) {
        self.data = data
        self.position = max(0, position)
        if self.position > 0 { synchronise() }
    }

    private mutating func synchronise() {
        while let start = nextStartCode() {
            if data[data.startIndex + start + 3] == 0xBA, isPackHeader(at: start) {
                position = start
                return
            }
            position = start + 4
        }
        position = data.count
    }

    private func isPackHeader(at start: Int) -> Bool {
        let first = byte(start + 4)
        if first & 0xC4 == 0x44 { return byte(start + 6) & 0x04 != 0 && byte(start + 8) & 0x04 != 0 }
        return first & 0xF1 == 0x21 && byte(start + 6) & 0x01 != 0
    }

    static func open(_ url: URL) throws -> Data {
        do {
            return try Data(contentsOf: url, options: .alwaysMapped)
        } catch {
            throw MediaError.unreadable
        }
    }

    mutating func next() throws -> PESPacket? {
        while let start = nextStartCode() {
            let code = data[data.startIndex + start + 3]
            switch code {
            case 0xBA:
                if let clock = clockReference(at: start) { timeline.advance(clockReference: clock) }
                position = start + packHeaderLength(at: start)
            case 0xBD, 0xC0...0xEF:
                if let packet = try packet(at: start, streamID: code) { return packet }
            case 0xBB...0xBF, 0xF0...0xFF:
                position = start + 6 + (length(at: start) ?? 0)
            default:
                position = start + 4
            }
        }
        return nil
    }

    mutating func nextVideoTimestamp() throws -> Int64? {
        while let packet = try next() {
            if packet.streamID == 0xE0, let pts = packet.pts { return pts }
        }
        return nil
    }

    private func byte(_ index: Int) -> UInt8 {
        index < data.count ? data[data.startIndex + index] : 0
    }

    private mutating func nextStartCode() -> Int? {
        var index = position
        let end = data.count - 3
        return data.withUnsafeBytes { (buffer: UnsafeRawBufferPointer) -> Int? in
            while index < end {
                if buffer[index + 2] > 1 {
                    index += 3
                } else if buffer[index + 2] == 1, buffer[index] == 0, buffer[index + 1] == 0, buffer[index + 3] >= 0xBA {
                    return index
                } else {
                    index += 1
                }
            }
            return nil
        }
    }

    private func packHeaderLength(at start: Int) -> Int {
        if byte(start + 4) & 0xC0 == 0x40 {
            return 14 + Int(byte(start + 13) & 0x07)
        }
        return 12
    }

    private func length(at start: Int) -> Int? {
        guard start + 6 <= data.count else { return nil }
        return Int(byte(start + 4)) << 8 | Int(byte(start + 5))
    }

    private mutating func packet(at start: Int, streamID: UInt8) throws -> PESPacket? {
        guard let declared = length(at: start), declared > 0 else {
            position = start + 4
            return nil
        }
        let end = min(start + 6 + declared, data.count)
        position = end
        var packet = PESPacket(streamID: streamID, payload: end..<end, offset: start)
        let bodyStart = byte(start + 6) & 0xC0 == 0x80
            ? try parseModernHeader(start + 6, into: &packet)
            : parseLegacyHeader(start + 6, into: &packet)
        guard bodyStart <= end else { return nil }
        packet.payload = bodyStart..<end
        packet.pts = timeline.map(packet.pts)
        packet.dts = timeline.map(packet.dts)
        return packet
    }

    private func clockReference(at start: Int) -> Int64? {
        let first = start + 4
        if byte(first) & 0xC0 == 0x40 {
            let high = Int64(byte(first) >> 3 & 0x07) << 30 | Int64(byte(first) & 0x03) << 28
            let middle = Int64(byte(first + 1)) << 20 | Int64(byte(first + 2) >> 3) << 15
                | Int64(byte(first + 2) & 0x03) << 13
            let low = Int64(byte(first + 3)) << 5 | Int64(byte(first + 4) >> 3)
            return high | middle | low
        }
        return byte(first) & 0xF0 == 0x20 ? timestamp(at: first) : nil
    }

    private func parseModernHeader(_ index: Int, into packet: inout PESPacket) throws -> Int {
        if byte(index) & 0x30 != 0 { throw MediaError.copyProtected }
        let flags = byte(index + 1) >> 6
        let headerLength = Int(byte(index + 2))
        if flags & 2 != 0, headerLength >= 5 { packet.pts = timestamp(at: index + 3) }
        if flags == 3, headerLength >= 10 { packet.dts = timestamp(at: index + 8) }
        return index + 3 + headerLength
    }

    private func parseLegacyHeader(_ start: Int, into packet: inout PESPacket) -> Int {
        var index = start
        while byte(index) == 0xFF, index - start < 16 { index += 1 }
        if byte(index) & 0xC0 == 0x40 { index += 2 }
        switch byte(index) & 0xF0 {
        case 0x20:
            packet.pts = timestamp(at: index)
            return index + 5
        case 0x30:
            packet.pts = timestamp(at: index)
            packet.dts = timestamp(at: index + 5)
            return index + 10
        default:
            return index + 1
        }
    }

    private func timestamp(at index: Int) -> Int64 {
        let high = Int64(byte(index) >> 1 & 0x07) << 30
        let middle = Int64(byte(index + 1)) << 22 | Int64(byte(index + 2) >> 1) << 15
        let low = Int64(byte(index + 3)) << 7 | Int64(byte(index + 4) >> 1)
        return high | middle | low
    }
}
