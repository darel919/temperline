// SPDX-License-Identifier: AGPL-3.0-only

enum SliceError: Error {
    case corrupt
}

struct MacroblockState {
    var type = 0
    var motionType = 0
    var fieldDCT = false
    var vectors = [MotionVector](repeating: MotionVector(), count: 4)
    var fieldSelect = [0, 0, 0, 0]
    var dualPrime = MotionVector()
}

struct SliceDecoder {
    let context: PictureContext
    var reader: BitReader
    var quantiserScale: Int32 = 2
    var dcPredictors: [Int32] = [0, 0, 0]
    var predictors = [MotionVector](repeating: MotionVector(), count: 4)
    var macroblock = MacroblockState()
    var column = 0
    var row: Int

    init(context: PictureContext, bytes: UnsafeBufferPointer<UInt8>, row: Int) {
        self.context = context
        self.reader = BitReader(bytes)
        self.row = row
        resetDCPredictors()
    }

    mutating func resetDCPredictors() {
        let value = Int32(1) << (context.header.intraDCPrecision + 7)
        dcPredictors.withUnsafeMutableBufferPointer { $0.update(repeating: value) }
    }

    mutating func resetMotionPredictors() {
        predictors.withUnsafeMutableBufferPointer { $0.update(repeating: MotionVector()) }
    }

    mutating func readQuantiserScale() {
        let code = reader.read(5)
        quantiserScale = context.header.nonLinearQuantiser
            ? QuantisationTables.nonLinearScale[code]
            : Int32(code * 2)
    }

    mutating func decode(block: UnsafeMutablePointer<Int32>) throws {
        readQuantiserScale()
        while reader.flag() {
            _ = reader.read(8)
            if reader.isExhausted { throw SliceError.corrupt }
        }
        var previous = row * context.macroblockWidth - 1
        let end = (row + 1) * context.macroblockWidth
        var first = true
        repeat {
            let address = previous + (try addressIncrement())
            guard address < end else { throw SliceError.corrupt }
            if !first {
                for skipped in (previous + 1)..<address { try skip(at: skipped) }
            }
            column = address - row * context.macroblockWidth
            try decodeMacroblock(block: block)
            context.decoded[address + (context.parity * context.rows * context.macroblockWidth)] = true
            previous = address
            first = false
        } while reader.peek(23) != 0 && !reader.isExhausted
    }

    private mutating func addressIncrement() throws -> Int {
        var total = 0
        while true {
            guard let value = MacroblockTables.addressIncrement.decode(&reader) else { throw SliceError.corrupt }
            if value != MacroblockTables.escape { return total + value }
            total += 33
            if total > context.macroblockWidth * context.macroblockHeight { throw SliceError.corrupt }
        }
    }

    private mutating func skip(at address: Int) throws {
        column = address - row * context.macroblockWidth
        resetDCPredictors()
        macroblock.motionType = context.isField ? 1 : 2
        macroblock.fieldSelect[0] = context.parity
        macroblock.fieldSelect[1] = context.parity
        switch context.header.codingType {
        case .intra:
            throw SliceError.corrupt
        case .predicted:
            resetMotionPredictors()
            macroblock.type = MacroblockType.forward
            macroblock.vectors[0] = MotionVector()
        case .bidirectional:
            macroblock.type &= MacroblockType.forward | MacroblockType.backward
            if macroblock.type == 0 { throw SliceError.corrupt }
            macroblock.vectors[0] = predictors[0]
            macroblock.vectors[1] = predictors[1]
            if context.isField { macroblock.motionType = 1 }
        }
        try predict()
        context.decoded[address + (context.parity * context.rows * context.macroblockWidth)] = true
    }
}
