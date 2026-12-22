// SPDX-License-Identifier: AGPL-3.0-only

public struct Plane: Sendable {
    public let width: Int
    public let height: Int
    public var samples: [UInt8]

    public init(width: Int, height: Int, fill: UInt8 = 0) {
        self.width = width
        self.height = height
        self.samples = [UInt8](repeating: fill, count: width * height)
    }

    public init(width: Int, height: Int, samples: [UInt8]) {
        precondition(samples.count == width * height, "plane size mismatch")
        self.width = width
        self.height = height
        self.samples = samples
    }
}

public struct VideoFrame: Sendable {
    public var luma: Plane
    public var cb: Plane
    public var cr: Plane
    public var presentationTime: Rational
    public var topFieldFirst: Bool
    public var repeatFirstField: Bool
    public var isProgressive: Bool
    public var isDamaged: Bool

    public init(
        luma: Plane, cb: Plane, cr: Plane, presentationTime: Rational,
        topFieldFirst: Bool, repeatFirstField: Bool = false, isProgressive: Bool = false, isDamaged: Bool = false
    ) {
        self.luma = luma
        self.cb = cb
        self.cr = cr
        self.presentationTime = presentationTime
        self.topFieldFirst = topFieldFirst
        self.repeatFirstField = repeatFirstField
        self.isProgressive = isProgressive
        self.isDamaged = isDamaged
    }
}
