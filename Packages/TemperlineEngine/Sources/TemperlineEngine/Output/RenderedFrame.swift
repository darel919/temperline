// SPDX-License-Identifier: AGPL-3.0-only

import CoreVideo
import Metal
import TemperlineMPEG

public struct RenderedFrame: @unchecked Sendable {
    public let pixelBuffer: CVPixelBuffer
    public let presentationTime: Rational
    let commands: any MTLCommandBuffer

    public func wait() throws {
        commands.waitUntilCompleted()
        if commands.status == .error { throw EngineError.renderFailed }
    }
}
