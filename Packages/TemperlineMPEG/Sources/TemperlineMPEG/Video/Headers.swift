// SPDX-License-Identifier: AGPL-3.0-only

struct SequenceHeader: Equatable {
    var width = 0
    var height = 0
    var aspectCode = 0
    var frameRateCode = 0
    var isProgressive = false
    var chromaFormat = 1
    var rateExtensionNumerator = 0
    var rateExtensionDenominator = 0

    var frameRate: Rational? {
        let table: [Rational] = [
            Rational(24000, 1001), Rational(24), Rational(25), Rational(30000, 1001),
            Rational(30), Rational(50), Rational(60000, 1001), Rational(60),
        ]
        guard (1...table.count).contains(frameRateCode) else { return nil }
        let extensionRatio = Rational(Int64(rateExtensionNumerator + 1), Int64(rateExtensionDenominator + 1))
        return table[frameRateCode - 1] * extensionRatio
    }

    var shape: DisplayShape {
        aspectCode == 3 ? .sixteenByNine : .fourByThree
    }

    var raster: Raster { Raster(width: width, height: height) }
}

struct QuantiserMatrices {
    var intra = QuantisationTables.intraDefault
    var nonIntra = QuantisationTables.nonIntraDefault

    mutating func readIntra(_ reader: inout BitReader) {
        for index in 0..<64 { intra[QuantisationTables.zigzag[index]] = Int32(reader.read(8)) }
    }

    mutating func readNonIntra(_ reader: inout BitReader) {
        for index in 0..<64 { nonIntra[QuantisationTables.zigzag[index]] = Int32(reader.read(8)) }
    }
}

enum PictureCodingType: Int {
    case intra = 1
    case predicted = 2
    case bidirectional = 3
}

enum PictureStructure: Int {
    case topField = 1
    case bottomField = 2
    case frame = 3
}

struct PictureHeader {
    var temporalReference = 0
    var codingType = PictureCodingType.intra
    var fCode = [[15, 15], [15, 15]]
    var intraDCPrecision = 0
    var structure = PictureStructure.frame
    var topFieldFirst = false
    var framePredictionFrameDCT = true
    var concealmentMotionVectors = false
    var nonLinearQuantiser = false
    var intraVLCFormat = false
    var alternateScan = false
    var repeatFirstField = false
    var progressiveFrame = true
}

enum HeaderParser {
    static func sequence(_ reader: inout BitReader, matrices: inout QuantiserMatrices) -> SequenceHeader {
        var header = SequenceHeader()
        header.width = reader.read(12)
        header.height = reader.read(12)
        header.aspectCode = reader.read(4)
        header.frameRateCode = reader.read(4)
        _ = reader.read(18)
        _ = reader.read(1)
        _ = reader.read(10)
        _ = reader.read(1)
        matrices = QuantiserMatrices()
        if reader.flag() { matrices.readIntra(&reader) }
        if reader.flag() { matrices.readNonIntra(&reader) }
        return header
    }

    static func sequenceExtension(_ reader: inout BitReader, into header: inout SequenceHeader) {
        _ = reader.read(8)
        header.isProgressive = reader.flag()
        header.chromaFormat = reader.read(2)
        header.width |= reader.read(2) << 12
        header.height |= reader.read(2) << 12
        _ = reader.read(12)
        _ = reader.read(1)
        _ = reader.read(8)
        _ = reader.read(1)
        header.rateExtensionNumerator = reader.read(2)
        header.rateExtensionDenominator = reader.read(5)
    }

    static func matrixExtension(_ reader: inout BitReader, into matrices: inout QuantiserMatrices) {
        if reader.flag() { matrices.readIntra(&reader) }
        if reader.flag() { matrices.readNonIntra(&reader) }
    }

    static func picture(_ reader: inout BitReader) -> PictureHeader? {
        var header = PictureHeader()
        header.temporalReference = reader.read(10)
        guard let type = PictureCodingType(rawValue: reader.read(3)) else { return nil }
        header.codingType = type
        return header
    }

    static func pictureExtension(_ reader: inout BitReader, into header: inout PictureHeader) {
        for direction in 0..<2 {
            for component in 0..<2 {
                header.fCode[direction][component] = reader.read(4)
            }
        }
        header.intraDCPrecision = reader.read(2)
        header.structure = PictureStructure(rawValue: reader.read(2)) ?? .frame
        header.topFieldFirst = reader.flag()
        header.framePredictionFrameDCT = reader.flag()
        header.concealmentMotionVectors = reader.flag()
        header.nonLinearQuantiser = reader.flag()
        header.intraVLCFormat = reader.flag()
        header.alternateScan = reader.flag()
        header.repeatFirstField = reader.flag()
        _ = reader.flag()
        header.progressiveFrame = reader.flag()
    }
}
