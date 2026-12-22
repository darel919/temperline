// SPDX-License-Identifier: AGPL-3.0-only

extension SliceDecoder {
    mutating func decodeIntraBlock(_ block: UnsafeMutablePointer<Int32>, component: Int) throws -> Int {
        block.update(repeating: 0, count: 64)
        let sizeTable = component == 0 ? MacroblockTables.dcSizeLuma : MacroblockTables.dcSizeChroma
        guard let size = sizeTable.decode(&reader) else { throw SliceError.corrupt }
        if size != 0 {
            var difference = reader.read(size)
            if difference < 1 << (size - 1) { difference -= (1 << size) - 1 }
            dcPredictors[component] = max(0, min(2047, dcPredictors[component] + Int32(difference)))
        }
        block[0] = dcPredictors[component] << (3 - context.header.intraDCPrecision)
        let table = context.header.intraVLCFormat ? CoefficientTables.one : CoefficientTables.zero
        return try decodeCoefficients(block, table: table, start: 1, isIntra: true)
    }

    mutating func decodeNonIntraBlock(_ block: UnsafeMutablePointer<Int32>) throws -> Int {
        block.update(repeating: 0, count: 64)
        return try decodeCoefficients(block, table: CoefficientTables.zero, start: 0, isIntra: false)
    }

    private mutating func decodeCoefficients(
        _ block: UnsafeMutablePointer<Int32>, table: VLCTable, start: Int, isIntra: Bool
    ) throws -> Int {
        let scan = context.header.alternateScan ? QuantisationTables.alternate : QuantisationTables.zigzag
        let matrix = isIntra ? context.matrices.intra : context.matrices.nonIntra
        var index = start
        var sum = block[0]
        var rowMask = isIntra ? 1 : 0
        if !isIntra && reader.peek(1) == 1 {
            reader.skip(1)
            let level: Int32 = reader.flag() ? -1 : 1
            block[0] = dequantise(level, weight: matrix[0], isIntra: false)
            sum = block[0]
            rowMask = 1
            index = 1
        }
        while true {
            guard let symbol = table.decode(&reader) else { throw SliceError.corrupt }
            if symbol == CoefficientTables.endOfBlock { break }
            let (run, level) = readRunLevel(symbol)
            index += run
            guard index < 64, level != 0 else { throw SliceError.corrupt }
            let position = scan[index]
            let value = dequantise(level, weight: matrix[position], isIntra: isIntra)
            block[position] = value
            sum &+= value
            rowMask |= 1 << (position >> 3)
            index += 1
        }
        if sum & 1 == 0 {
            block[63] ^= 1
            rowMask |= 1 << 7
        }
        return rowMask
    }

    private mutating func readRunLevel(_ symbol: Int) -> (Int, Int32) {
        if symbol == CoefficientTables.escape {
            let run = reader.read(6)
            let level = reader.read(12)
            return (run, Int32(level >= 2048 ? level - 4096 : level))
        }
        let level = Int32(symbol & 0xFF)
        return (symbol >> 8, reader.flag() ? -level : level)
    }

    private func dequantise(_ level: Int32, weight: Int32, isIntra: Bool) -> Int32 {
        let bias: Int32 = isIntra ? 0 : level.signum()
        let value = (2 * level + bias) * weight * quantiserScale / 32
        return max(-2048, min(2047, value))
    }
}
