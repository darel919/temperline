// SPDX-License-Identifier: AGPL-3.0-only

struct BitReader {
    private let bytes: UnsafeBufferPointer<UInt8>
    private var index: Int
    private var cache: UInt64 = 0
    private var available = 0
    private(set) var bitsPastEnd = 0

    init(_ bytes: UnsafeBufferPointer<UInt8>) {
        self.bytes = bytes
        self.index = 0
        refill()
    }

    private mutating func refill() {
        while available <= 56 {
            var next: UInt64 = 0
            if index < bytes.count {
                next = UInt64(bytes[index])
            } else {
                bitsPastEnd += 8
            }
            cache |= next << (56 - available)
            available += 8
            index += 1
        }
    }

    var isExhausted: Bool { bitsPastEnd > 64 }

    mutating func peek(_ count: Int) -> Int {
        Int(truncatingIfNeeded: cache >> (64 - count))
    }

    mutating func skip(_ count: Int) {
        cache <<= count
        available -= count
        if available < 32 { refill() }
    }

    mutating func read(_ count: Int) -> Int {
        guard count > 0 else { return 0 }
        let value = peek(count)
        skip(count)
        return value
    }

    mutating func flag() -> Bool {
        read(1) == 1
    }
}
