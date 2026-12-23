// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineRust

public struct VideoReader: FrameSource {
    private let data: Data
    private let position: Int
    private let origin: Int64?
    private var reader: RustVideoReader?

    public init(url: URL) throws {
        self.init(data: try ProgramStream.open(url))
    }

    init(data: Data, startingAt position: Int = 0, origin: Int64? = nil) {
        self.data = data
        self.position = position
        self.origin = origin
    }

    public mutating func next() throws -> VideoFrame? {
        do {
            let reader = try reader ?? RustVideoReader(data: data, position: position, origin: origin)
            self.reader = reader
            return try reader.next().map(VideoFrame.init(picture:))
        } catch let failure as RustFailure {
            throw MediaError(failure)
        }
    }
}

private extension VideoFrame {
    init(picture: RustPicture) {
        self.init(
            luma: Plane(width: picture.width, height: picture.height, samples: picture.luma),
            cb: Plane(width: picture.chromaWidth, height: picture.chromaHeight, samples: picture.cb),
            cr: Plane(width: picture.chromaWidth, height: picture.chromaHeight, samples: picture.cr),
            presentationTime: Rational(picture.timeNumerator, picture.timeDenominator),
            topFieldFirst: picture.topFieldFirst, repeatFirstField: picture.repeatFirstField,
            isProgressive: picture.isProgressive, isDamaged: picture.isDamaged)
    }
}

private extension MediaError {
    init(_ failure: RustFailure) {
        self = switch failure.kind {
        case .notStandardDefinition: .notStandardDefinition
        case .copyProtected: .copyProtected
        case .unreadable, .allocationFailed, .renderFailed: .unreadable
        }
    }
}
