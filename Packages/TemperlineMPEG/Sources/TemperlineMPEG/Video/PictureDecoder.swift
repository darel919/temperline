// SPDX-License-Identifier: AGPL-3.0-only

import Dispatch

struct SliceData: Sendable {
    var row: Int
    var bytes: [UInt8]
}

enum PictureDecoder {
    static func decode(_ slices: [SliceData], context: PictureContext) {
        DispatchQueue.concurrentPerform(iterations: slices.count) { index in
            let slice = slices[index]
            guard slice.row < context.rows else { return }
            slice.bytes.withUnsafeBufferPointer { bytes in
                withUnsafeTemporaryAllocation(of: Int32.self, capacity: 64) { block in
                    guard let base = block.baseAddress else { return }
                    base.initialize(repeating: 0, count: 64)
                    var decoder = SliceDecoder(context: context, bytes: bytes, row: slice.row)
                    do {
                        try decoder.decode(block: base)
                    } catch {
                        context.destination.isDamaged = true
                    }
                }
            }
        }
    }

    static func conceal(_ context: PictureContext) {
        let base = context.parity * context.rows * context.macroblockWidth
        for address in 0..<(context.rows * context.macroblockWidth) where !context.decoded[base + address] {
            context.destination.isDamaged = true
            guard let source = context.forward ?? context.backward, source !== context.destination else { continue }
            let column = address % context.macroblockWidth
            let row = address / context.macroblockWidth
            let planes = [
                (context.destination.luma, source.luma, 16),
                (context.destination.cb, source.cb, 8),
                (context.destination.cr, source.cr, 8),
            ]
            for (target, origin, size) in planes {
                let targetView = context.isField ? target.field(context.parity) : target
                let originView = context.isField ? origin.field(context.parity) : origin
                for line in 0..<size {
                    let start = (row * size + line)
                    (targetView.base + start * targetView.stride + column * size)
                        .update(from: originView.base + start * originView.stride + column * size, count: size)
                }
            }
        }
    }
}
