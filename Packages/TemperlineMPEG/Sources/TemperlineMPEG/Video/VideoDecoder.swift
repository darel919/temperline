// SPDX-License-Identifier: AGPL-3.0-only

struct VideoDecoder {
    private(set) var sequence = SequenceHeader()
    private var hasSequence = false
    private var matrices = QuantiserMatrices()
    private var picture: PictureHeader?
    private var pictureTimestamp: Int64?
    private var hasCodingExtension = false
    private var slices: [SliceData] = []
    private var forward: PictureBuffer?
    private var backward: PictureBuffer?
    private var current: PictureBuffer?
    private var firstFieldParity: Int?
    private var closedGroup = false
    private var pool: [PictureBuffer] = []
    private var ready: [PictureBuffer] = []

    mutating func consume(_ unit: StreamUnit) throws {
        switch unit.code {
        case 0x00:
            try finishPicture()
            picture = unit.body.withUnsafeBufferPointer { bytes in
                var reader = BitReader(bytes)
                return HeaderParser.picture(&reader)
            }
            pictureTimestamp = unit.pts
        case 0x01...0xAF:
            if picture != nil { slices.append(SliceData(row: Int(unit.code) - 1, bytes: unit.body)) }
        case 0xB3:
            try finishPicture()
            try readSequence(unit.body)
        case 0xB5:
            readExtension(unit.body)
        case 0xB8:
            try finishPicture()
            closedGroup = unit.body.count > 3 && unit.body[3] & 0x40 != 0
        case 0xB7:
            try finishPicture()
        default:
            break
        }
    }

    mutating func flush() throws {
        try finishPicture()
        if let pending = backward {
            ready.append(pending)
            backward = nil
        }
    }

    mutating func takeFrame() -> (frame: VideoFrame, pts: Int64?)? {
        guard !ready.isEmpty else { return nil }
        let buffer = ready.removeFirst()
        let width = sequence.width
        let height = sequence.height
        let frame = VideoFrame(
            luma: buffer.cropped(buffer.luma, width: width, height: height),
            cb: buffer.cropped(buffer.cb, width: width / 2, height: height / 2),
            cr: buffer.cropped(buffer.cr, width: width / 2, height: height / 2),
            presentationTime: .zero, topFieldFirst: buffer.topFieldFirst,
            repeatFirstField: buffer.repeatFirstField, isProgressive: buffer.isProgressive,
            isDamaged: buffer.isDamaged)
        let pts = buffer.pts
        if buffer !== forward && buffer !== backward { pool.append(buffer) }
        return (frame, pts)
    }

    private mutating func readSequence(_ body: [UInt8]) throws {
        let header = body.withUnsafeBufferPointer { bytes in
            var reader = BitReader(bytes)
            return HeaderParser.sequence(&reader, matrices: &matrices)
        }
        if hasSequence && (header.width != sequence.width || header.height != sequence.height) {
            throw MediaError.unreadable
        }
        guard Raster.supported.contains(header.raster) else { throw MediaError.notStandardDefinition }
        let keepProgressive = sequence.isProgressive
        sequence = header
        sequence.isProgressive = keepProgressive
        hasSequence = true
    }

    private mutating func readExtension(_ body: [UInt8]) {
        body.withUnsafeBufferPointer { bytes in
            var reader = BitReader(bytes)
            switch reader.read(4) {
            case 1:
                HeaderParser.sequenceExtension(&reader, into: &sequence)
            case 3:
                HeaderParser.matrixExtension(&reader, into: &matrices)
            case 8:
                guard var header = picture else { return }
                HeaderParser.pictureExtension(&reader, into: &header)
                picture = header
                hasCodingExtension = true
            default:
                break
            }
        }
    }

    private mutating func finishPicture() throws {
        defer {
            picture = nil
            hasCodingExtension = false
            slices.removeAll(keepingCapacity: true)
        }
        guard let header = picture, hasSequence, !slices.isEmpty else { return }
        guard hasCodingExtension, sequence.chromaFormat == 1 else { throw MediaError.unreadable }
        let parity = header.structure == .bottomField ? 1 : 0
        let isSecondField = header.structure != .frame && firstFieldParity == 1 - parity && current != nil
        if !isSecondField {
            guard begin(header) else { return }
        }
        decodeInto(header, isSecondField: isSecondField)
        if header.structure == .frame || isSecondField {
            firstFieldParity = nil
            if header.codingType == .bidirectional, let finished = current { ready.append(finished) }
            current = nil
        } else {
            firstFieldParity = parity
        }
    }

    private mutating func begin(_ header: PictureHeader) -> Bool {
        if header.codingType == .bidirectional {
            guard backward != nil, forward != nil || closedGroup else { return false }
            current = makeBuffer(header)
            return true
        }
        guard header.codingType == .intra || backward != nil else { return false }
        if let pending = backward { ready.append(pending) }
        if let retired = forward, !ready.contains(where: { $0 === retired }) { pool.append(retired) }
        forward = backward
        let buffer = makeBuffer(header)
        backward = buffer
        current = buffer
        return true
    }

    private mutating func makeBuffer(_ header: PictureHeader) -> PictureBuffer {
        let width = (sequence.width + 15) / 16 * 16
        let height = macroblockHeight * 16
        let buffer: PictureBuffer
        if let index = pool.firstIndex(where: { candidate in !ready.contains { $0 === candidate } }) {
            buffer = pool.remove(at: index)
        } else {
            buffer = PictureBuffer(width: width, height: height)
        }
        let isField = header.structure != .frame
        buffer.topFieldFirst = isField ? header.structure == .topField : header.topFieldFirst
        buffer.repeatFirstField = header.repeatFirstField
        buffer.isProgressive = !isField && header.progressiveFrame
        buffer.isDamaged = false
        buffer.pts = pictureTimestamp
        return buffer
    }

    private var macroblockHeight: Int {
        sequence.isProgressive ? (sequence.height + 15) / 16 : (sequence.height + 31) / 32 * 2
    }

    private func decodeInto(_ header: PictureHeader, isSecondField: Bool) {
        guard let destination = current else { return }
        let macroblockWidth = (sequence.width + 15) / 16
        let count = macroblockWidth * macroblockHeight
        let decoded = UnsafeMutablePointer<Bool>.allocate(capacity: count)
        decoded.initialize(repeating: false, count: count)
        defer { decoded.deallocate() }
        let isBidirectional = header.codingType == .bidirectional
        let context = PictureContext(
            header: header, matrices: matrices, destination: destination, forward: forward,
            backward: isBidirectional ? backward : nil, isSecondField: isSecondField,
            macroblockWidth: macroblockWidth, macroblockHeight: macroblockHeight, decoded: decoded)
        PictureDecoder.decode(slices, context: context)
        PictureDecoder.conceal(context)
    }
}
