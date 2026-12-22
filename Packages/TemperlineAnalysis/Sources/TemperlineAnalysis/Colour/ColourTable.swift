// SPDX-License-Identifier: AGPL-3.0-only

import simd

public struct ColourTable: Sendable, Equatable {
    public static let size = 33
    public var values: [SIMD3<Float>]

    public init(values: [SIMD3<Float>]) {
        precondition(values.count == Self.size * Self.size * Self.size, "colour table size mismatch")
        self.values = values
    }

    public subscript(y: Int, cb: Int, cr: Int) -> SIMD3<Float> {
        get { values[y + Self.size * (cb + Self.size * cr)] }
        set { values[y + Self.size * (cb + Self.size * cr)] = newValue }
    }

    public static let identity: ColourTable = {
        var values = [SIMD3<Float>](repeating: .zero, count: size * size * size)
        for cr in 0..<size {
            for cb in 0..<size {
                for y in 0..<size {
                    values[y + size * (cb + size * cr)] = SIMD3(
                        Float(y) / Float(size - 1),
                        Float(cb) / Float(size - 1),
                        Float(cr) / Float(size - 1)
                    )
                }
            }
        }
        return ColourTable(values: values)
    }()

    public static func bake(values source: ColourValues, manual: ManualAdjustment) -> ColourTable {
        let effective = effectiveValues(source, manual)
        guard !effective.isIdentity else { return .identity }
        var table = identity
        for crIndex in 0..<size {
            for cbIndex in 0..<size {
                for yIndex in 0..<size {
                    let input = SIMD3(
                        Float(yIndex) / Float(size - 1),
                        Float(cbIndex) / Float(size - 1),
                        Float(crIndex) / Float(size - 1)
                    )
                    table[yIndex, cbIndex, crIndex] = ColourBake.transform(input, values: effective)
                }
            }
        }
        return table
    }

    static func effectiveValues(_ source: ColourValues, _ manual: ManualAdjustment) -> ColourValues {
        let amount = min(max(manual.amount, 0), 1.5)
        let brightness = min(max(manual.brightness, -1), 1)
        let contrast = min(max(manual.contrast, -1), 1)
        let warmth = min(max(manual.warmth, -1), 1)
        let colour = min(max(manual.colour, -1), 1)
        var values = manual.autoColour ? source.scaled(by: amount) : ColourValues()
        values.black += brightness * 30
        values.contrast += contrast * 0.25
        values.colour = max(0, values.colour * (1 + colour))
        let warmthShift = SIMD2<Float>(warmth, -warmth) * 0.02
        values.midTint += warmthShift
        values.shadowTint += warmthShift * 0.5
        values.highlightTint += warmthShift * 0.5
        return values
    }
}
