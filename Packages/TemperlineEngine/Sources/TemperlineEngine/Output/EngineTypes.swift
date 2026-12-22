// SPDX-License-Identifier: AGPL-3.0-only

import CoreVideo
import Metal
import TemperlineAnalysis
import TemperlineMPEG

public enum DetailLevel: String, Sendable, Codable, CaseIterable {
    case off
    case natural
    case crisp

    var strength: Float {
        switch self {
        case .off: 0
        case .natural: 0.55
        case .crisp: 1.0
        }
    }
}

public struct EngineConfiguration: Sendable, Equatable {
    public var source: Raster
    public var output: Raster
    public var scan: ScanType
    public var tenBit: Bool
    public var detail: DetailLevel

    public init(source: Raster, output: Raster, scan: ScanType, tenBit: Bool, detail: DetailLevel) {
        self.source = source
        self.output = output
        self.scan = scan
        self.tenBit = tenBit
        self.detail = detail
    }

    public var pixelFormat: OSType {
        tenBit ? kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange : kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange
    }
}

public struct RenderedFrame: @unchecked Sendable {
    public let pixelBuffer: CVPixelBuffer
    public let presentationTime: Rational
    let commands: any MTLCommandBuffer

    public var isEightBit: Bool {
        CVPixelBufferGetPixelFormatType(pixelBuffer) == kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange
    }

    public func wait() throws {
        commands.waitUntilCompleted()
        if commands.status == .error { throw EngineError.renderFailed }
    }
}
