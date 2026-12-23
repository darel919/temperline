// SPDX-License-Identifier: AGPL-3.0-only

import Metal

public enum EngineError: Error, Sendable {
    case noDevice
    case missingKernel(String)
    case allocationFailed
    case renderFailed
}

public final class MetalContext: Sendable {
    public let device: any MTLDevice

    public init() throws {
        guard let device = MTLCreateSystemDefaultDevice() else { throw EngineError.noDevice }
        self.device = device
    }
}
