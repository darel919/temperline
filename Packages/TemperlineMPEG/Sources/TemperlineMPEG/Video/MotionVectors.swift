// SPDX-License-Identifier: AGPL-3.0-only

extension SliceDecoder {
    private var isDualPrime: Bool { macroblock.motionType == 3 }

    mutating func readMotionVectors(direction: Int) throws {
        let fieldPicture = context.isField
        let count = fieldPicture
            ? (macroblock.motionType == 2 ? 2 : 1)
            : (macroblock.motionType == 1 ? 2 : 1)
        let fieldFormat = fieldPicture || macroblock.motionType != 2
        let scaled = fieldFormat && !fieldPicture
        if count == 1 {
            if fieldFormat && !isDualPrime { macroblock.fieldSelect[direction] = reader.read(1) }
            try readVector(slot: direction, direction: direction, scaled: scaled)
            predictors[2 + direction] = predictors[direction]
        } else {
            for index in 0..<2 {
                macroblock.fieldSelect[index * 2 + direction] = reader.read(1)
                try readVector(slot: index * 2 + direction, direction: direction, scaled: scaled)
            }
        }
    }

    private mutating func readVector(slot: Int, direction: Int, scaled: Bool) throws {
        let x = try readComponent(predictors[slot].x, fCode: context.header.fCode[direction][0])
        if isDualPrime { macroblock.dualPrime.x = readDualPrimeDelta() }
        let predicted = scaled ? predictors[slot].y >> 1 : predictors[slot].y
        let y = try readComponent(predicted, fCode: context.header.fCode[direction][1])
        if isDualPrime { macroblock.dualPrime.y = readDualPrimeDelta() }
        macroblock.vectors[slot] = MotionVector(x: x, y: y)
        predictors[slot] = MotionVector(x: x, y: scaled ? y * 2 : y)
    }

    private mutating func readComponent(_ prediction: Int, fCode: Int) throws -> Int {
        guard let magnitude = MacroblockTables.motionMagnitude.decode(&reader) else { throw SliceError.corrupt }
        if magnitude == 0 { return prediction }
        guard (1...9).contains(fCode) else { throw SliceError.corrupt }
        let negative = reader.flag()
        let size = fCode - 1
        var delta = ((magnitude - 1) << size) + reader.read(size) + 1
        if negative { delta = -delta }
        let range = 32 << size
        var value = prediction + delta
        if value < -(range / 2) { value += range }
        if value >= range / 2 { value -= range }
        return value
    }

    private mutating func readDualPrimeDelta() -> Int {
        if !reader.flag() { return 0 }
        return reader.flag() ? -1 : 1
    }
}
