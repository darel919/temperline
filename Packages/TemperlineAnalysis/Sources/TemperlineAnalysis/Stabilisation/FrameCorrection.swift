// SPDX-License-Identifier: AGPL-3.0-only

public struct FrameCorrection: Sendable, Equatable {
    public var x: Float
    public var y: Float
    public var angle: Float
    public var zoom: Float

    public init(x: Float = 0, y: Float = 0, angle: Float = 0, zoom: Float = 1) {
        self.x = x
        self.y = y
        self.angle = angle
        self.zoom = zoom
    }
}
