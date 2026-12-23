// SPDX-License-Identifier: AGPL-3.0-only

import CoreVideo
import TemperlineMPEG

public struct RenderedFrame: @unchecked Sendable {
    public let pixelBuffer: CVPixelBuffer
    public let presentationTime: Rational

    public func wait() throws {}
}
