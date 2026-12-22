// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineAnalysis
import TemperlineEngine
import TemperlineMPEG

public enum VideoFormat: String, Sendable, Codable, CaseIterable {
    case hevc
    case h264
}

public struct OutputSettings: Sendable, Equatable, Codable {
    public var format: VideoFormat
    public var size: SizeSetting
    public var detail: DetailLevel

    public init(format: VideoFormat = .hevc, size: SizeSetting = .hd720, detail: DetailLevel = .natural) {
        self.format = format
        self.size = size
        self.detail = detail
    }
}

extension ClipSettings {
    public var manualAdjustment: ManualAdjustment {
        ManualAdjustment(
            autoColour: autoColour, amount: Float(amount / 100), brightness: Float(brightness / 100),
            contrast: Float(contrast / 100), warmth: Float(warmth / 100), colour: Float(colour / 100))
    }

    public func applied(to info: ClipInfo) -> ClipInfo {
        var result = info
        switch fieldOrder {
        case .automatic: break
        case .topFirst: (result.scan, result.scanSource) = (.topFirst, .user)
        case .bottomFirst: (result.scan, result.scanSource) = (.bottomFirst, .user)
        }
        switch shape {
        case .automatic: break
        case .fourByThree: result.shape = .fourByThree
        case .sixteenByNine: result.shape = .sixteenByNine
        }
        return result
    }
}
