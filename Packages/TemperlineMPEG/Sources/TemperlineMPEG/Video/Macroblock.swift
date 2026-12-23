// SPDX-License-Identifier: AGPL-3.0-only

extension SliceDecoder {
    mutating func decodeMacroblock(block: UnsafeMutablePointer<Int32>) throws {
        try readModes()
        let isIntra = macroblock.type & MacroblockType.intra != 0
        if isIntra {
            if context.header.concealmentMotionVectors {
                try readMotionVectors(direction: 0)
                reader.skip(1)
            } else {
                resetMotionPredictors()
            }
        } else {
            resetDCPredictors()
            try readNonIntraMotion()
            try predict()
        }
        try decodeResidual(block: block, isIntra: isIntra)
    }

    private mutating func readModes() throws {
        let table: VLCTable
        switch context.header.codingType {
        case .intra: table = MacroblockTables.typeI
        case .predicted: table = MacroblockTables.typeP
        case .bidirectional: table = MacroblockTables.typeB
        }
        guard let type = table.decode(&reader) else { throw SliceError.corrupt }
        macroblock.type = type
        let moves = type & (MacroblockType.forward | MacroblockType.backward) != 0
        macroblock.motionType = context.isField ? 1 : 2
        if moves && (context.isField || !context.header.framePredictionFrameDCT) {
            macroblock.motionType = reader.read(2)
            if macroblock.motionType == 0 { throw SliceError.corrupt }
        }
        macroblock.fieldDCT = false
        let coded = type & (MacroblockType.intra | MacroblockType.pattern) != 0
        if !context.isField && !context.header.framePredictionFrameDCT && coded {
            macroblock.fieldDCT = reader.flag()
        }
        if type & MacroblockType.quant != 0 { readQuantiserScale() }
    }

    private mutating func readNonIntraMotion() throws {
        if macroblock.type & MacroblockType.forward != 0 {
            try readMotionVectors(direction: 0)
        }
        if macroblock.type & MacroblockType.backward != 0 {
            try readMotionVectors(direction: 1)
        }
        if context.header.codingType == .predicted && macroblock.type & MacroblockType.forward == 0 {
            resetMotionPredictors()
            macroblock.type |= MacroblockType.forward
            macroblock.motionType = context.isField ? 1 : 2
            macroblock.vectors[0] = MotionVector()
            macroblock.fieldSelect[0] = context.parity
        }
    }

    private mutating func decodeResidual(block: UnsafeMutablePointer<Int32>, isIntra: Bool) throws {
        var pattern = isIntra ? 63 : 0
        if macroblock.type & MacroblockType.pattern != 0 {
            guard let value = MacroblockTables.codedBlockPattern.decode(&reader) else { throw SliceError.corrupt }
            pattern = value
        }
        for index in 0..<6 where pattern & (32 >> index) != 0 {
            let rowMask = try isIntra
                ? decodeIntraBlock(block, component: index < 4 ? 0 : index - 3)
                : decodeNonIntraBlock(block)
            InverseDCT.transform(block, rowMask: rowMask)
            write(block, index: index, isIntra: isIntra)
        }
    }

    private func write(_ block: UnsafeMutablePointer<Int32>, index: Int, isIntra: Bool) {
        let buffer = context.destination
        var plane = index < 4 ? buffer.luma : (index == 4 ? buffer.cb : buffer.cr)
        if context.isField { plane = plane.field(context.parity) }
        var x = column * 8
        var y = row * 8
        var stride = plane.stride
        if index < 4 {
            x = column * 16 + (index & 1) * 8
            y = row * 16
            if macroblock.fieldDCT {
                y += index >> 1
                stride *= 2
            } else {
                y += (index >> 1) * 8
            }
        }
        var target = plane.base + y * plane.stride + x
        for line in 0..<8 {
            var value = UnsafeRawPointer(block + line * 8).loadUnaligned(as: SIMD8<Int32>.self)
            if !isIntra {
                let predicted = UnsafeRawPointer(target).loadUnaligned(as: SIMD8<UInt8>.self)
                value &+= SIMD8<Int32>(truncatingIfNeeded: predicted)
            }
            let clamped = value.clamped(lowerBound: .zero, upperBound: SIMD8(repeating: 255))
            UnsafeMutableRawPointer(target)
                .storeBytes(of: SIMD8<UInt8>(truncatingIfNeeded: clamped), as: SIMD8<UInt8>.self)
            target += stride
        }
    }
}
