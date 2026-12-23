// SPDX-License-Identifier: AGPL-3.0-only

struct VLCTable: Sendable {
    private static let firstBits = 8
    private static let linked: UInt32 = 1 << 31

    private let width: Int
    private let entries: [UInt32]

    init(_ codes: [(String, Int)]) {
        let longest = codes.map { $0.0.count }.max() ?? 1
        let first = min(longest, Self.firstBits)
        var table = [UInt32](repeating: 0, count: 1 << first)
        var long: [Int: [(Int, Int, Int)]] = [:]
        for (code, value) in codes {
            let prefix = code.reduce(0) { $0 << 1 | ($1 == "1" ? 1 : 0) }
            if code.count <= first {
                Self.fill(&table, at: 0, prefix: prefix, spare: first - code.count, value: value, length: code.count)
            } else {
                long[prefix >> (code.count - first), default: []].append((prefix, code.count, value))
            }
        }
        for (head, group) in long {
            let extra = (group.map { $0.1 }.max() ?? first) - first
            let offset = table.count
            table[head] = Self.linked | UInt32(offset) << 8 | UInt32(extra)
            table += [UInt32](repeating: 0, count: 1 << extra)
            for (prefix, length, value) in group {
                let tail = prefix & ((1 << (length - first)) - 1)
                Self.fill(&table, at: offset, prefix: tail, spare: first + extra - length, value: value, length: length)
            }
        }
        width = first
        entries = table
    }

    private static func fill(
        _ table: inout [UInt32], at offset: Int, prefix: Int, spare: Int, value: Int, length: Int
    ) {
        let entry = UInt32(value) << 8 | UInt32(length)
        for suffix in 0..<(1 << spare) {
            table[offset + (prefix << spare | suffix)] = entry
        }
    }

    @inline(__always)
    func decode(_ reader: inout BitReader) -> Int? {
        var entry = entries[reader.peek(width)]
        if entry & Self.linked != 0 {
            let extra = Int(entry & 0xFF)
            let tail = reader.peek(width + extra) & ((1 << extra) - 1)
            entry = entries[Int((entry & ~Self.linked) >> 8) + tail]
        }
        let length = Int(entry & 0xFF)
        guard length > 0 else { return nil }
        reader.skip(length)
        return Int(entry >> 8)
    }
}
