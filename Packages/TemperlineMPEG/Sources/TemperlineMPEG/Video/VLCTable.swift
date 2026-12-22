// SPDX-License-Identifier: AGPL-3.0-only

struct VLCTable: Sendable {
    let width: Int
    private let entries: [UInt32]

    init(_ codes: [(String, Int)]) {
        let longest = codes.map { $0.0.count }.max() ?? 1
        var table = [UInt32](repeating: 0, count: 1 << longest)
        for (code, value) in codes {
            let prefix = code.reduce(0) { $0 << 1 | ($1 == "1" ? 1 : 0) }
            let spare = longest - code.count
            let entry = UInt32(value) << 8 | UInt32(code.count)
            for suffix in 0..<(1 << spare) {
                table[prefix << spare | suffix] = entry
            }
        }
        width = longest
        entries = table
    }

    @inline(__always)
    func decode(_ reader: inout BitReader) -> Int? {
        let entry = entries[reader.peek(width)]
        let length = Int(entry & 0xFF)
        guard length > 0 else { return nil }
        reader.skip(length)
        return Int(entry >> 8)
    }
}
