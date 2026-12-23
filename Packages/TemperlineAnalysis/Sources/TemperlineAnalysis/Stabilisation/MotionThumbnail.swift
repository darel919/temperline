// SPDX-License-Identifier: AGPL-3.0-only

import TemperlineMPEG

struct MotionThumbnail: Sendable {
    static let reduction = 4

    let width: Int
    let height: Int
    let origin: SIMD2<Float>
    let samples: [UInt8]

    init(luma: Plane, parity: Int?) {
        let reduction = Self.reduction
        let lineStep = parity == nil ? 1 : 2
        let start = parity ?? 0
        let columns = luma.width / reduction
        let rows = luma.height / reduction
        var reduced = [UInt8](repeating: 0, count: columns * rows)
        let lines = reduction / lineStep
        let area = lines * reduction
        luma.samples.withUnsafeBufferPointer { source in
            for row in 0..<rows {
                for column in 0..<columns {
                    var sum = 0
                    for line in 0..<lines {
                        let origin = (row * reduction + start + line * lineStep) * luma.width + column * reduction
                        for offset in 0..<reduction { sum += Int(source[origin + offset]) }
                    }
                    reduced[row * columns + column] = UInt8(sum / area)
                }
            }
        }
        width = columns
        height = rows
        let centre = Float(reduction - 1) / 2
        origin = SIMD2(centre, parity.map { Float($0 + 1) } ?? centre)
        samples = reduced
    }
}
