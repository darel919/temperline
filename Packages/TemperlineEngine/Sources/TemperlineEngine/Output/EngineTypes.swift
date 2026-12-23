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
    public var draft: Bool
    public var remaster: Bool

    public init(
        source: Raster, output: Raster, scan: ScanType, tenBit: Bool, detail: DetailLevel, draft: Bool = false,
        remaster: Bool = false
    ) {
        self.source = source
        self.output = output
        self.scan = scan
        self.tenBit = tenBit
        self.detail = detail
        self.draft = draft
        self.remaster = remaster
    }

    var recoversDetail: Bool {
        remaster && !draft && scan != .progressive
    }

    var sharpening: Float {
        detail.strength * (recoversDetail ? 0.5 : 1)
    }

    var detailRaster: Raster {
        guard recoversDetail else { return source }
        return Raster(
            width: min(max(output.width, source.width), source.width * 2),
            height: min(max(output.height, source.height), source.height * 2))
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
