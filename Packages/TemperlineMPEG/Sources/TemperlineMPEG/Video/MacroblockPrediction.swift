// SPDX-License-Identifier: AGPL-3.0-only

struct PredictionRequest {
    var direction: Int
    var sourceParity: Int?
    var destinationParity: Int?
    var vector: MotionVector
    var rowOffset = 0
    var rows: Int
    var average: Bool
}

extension SliceDecoder {
    mutating func predict() throws {
        if macroblock.motionType == 3 {
            try predictDualPrime()
            return
        }
        var average = false
        for direction in 0..<2 {
            let flag = direction == 0 ? MacroblockType.forward : MacroblockType.backward
            if macroblock.type & flag == 0 { continue }
            try predict(direction: direction, average: average)
            average = true
        }
    }

    private mutating func predict(direction: Int, average: Bool) throws {
        if context.isField {
            let halves = macroblock.motionType == 2 ? 2 : 1
            for half in 0..<halves {
                let slot = half * 2 + direction
                try run(PredictionRequest(
                    direction: direction, sourceParity: macroblock.fieldSelect[slot],
                    destinationParity: context.parity, vector: macroblock.vectors[slot],
                    rowOffset: half * 8, rows: halves == 2 ? 8 : 16, average: average))
            }
        } else if macroblock.motionType == 1 {
            for target in 0..<2 {
                let slot = target * 2 + direction
                try run(PredictionRequest(
                    direction: direction, sourceParity: macroblock.fieldSelect[slot],
                    destinationParity: target, vector: macroblock.vectors[slot], rows: 8, average: average))
            }
        } else {
            try run(PredictionRequest(
                direction: direction, vector: macroblock.vectors[direction], rows: 16, average: average))
        }
    }

    private mutating func predictDualPrime() throws {
        let vector = macroblock.vectors[0]
        let targets = context.isField ? [context.parity] : [0, 1]
        for target in targets {
            let rows = context.isField ? 16 : 8
            var distance = 1
            if !context.isField { distance = (target == 0) == context.header.topFieldFirst ? 1 : 3 }
            var opposite = MotionVector(
                x: ((vector.x * distance + (vector.x > 0 ? 1 : 0)) >> 1) + macroblock.dualPrime.x,
                y: ((vector.y * distance + (vector.y > 0 ? 1 : 0)) >> 1) + macroblock.dualPrime.y)
            opposite.y += target == 0 ? -1 : 1
            try run(PredictionRequest(
                direction: 0, sourceParity: target, destinationParity: target,
                vector: vector, rows: rows, average: false))
            try run(PredictionRequest(
                direction: 0, sourceParity: 1 - target, destinationParity: target,
                vector: opposite, rows: rows, average: true))
        }
    }

    private func run(_ request: PredictionRequest) throws {
        let parity = request.sourceParity ?? 0
        guard let reference = context.referenceBuffer(direction: request.direction, fieldParity: parity) else {
            throw SliceError.corrupt
        }
        let destination = context.destination
        let planes = [
            (destination.luma, reference.luma, 16, request.vector),
            (destination.cb, reference.cb, 8, request.vector.chroma),
            (destination.cr, reference.cr, 8, request.vector.chroma),
        ]
        for (target, source, size, vector) in planes {
            let scale = 16 / size
            let targetView = request.destinationParity.map { target.field($0) } ?? target
            let sourceView = request.sourceParity.map { source.field($0) } ?? source
            let height = request.rows / scale
            let step = context.isField || request.destinationParity == nil ? size : size / 2
            let region = Region(
                x: column * size, y: row * step + request.rowOffset / scale, width: size, height: height)
            Prediction.apply(targetView, from: sourceView, region: region, vector: vector, average: request.average)
        }
    }
}
