// SPDX-License-Identifier: AGPL-3.0-only

import AVFoundation
import Foundation
import TemperlineAnalysis
import TemperlineEngine
import TemperlineMPEG

public struct PreviewSource: Sendable {
    public var url: URL
    public var info: ClipInfo
    public var colour: ColourPlan
    public var manual: ManualAdjustment
    public var size: SizeSetting
    public var detail: DetailLevel
    public var stabilisation: Double?
    public var remaster: Bool
    public var fullQuality: Bool

    public init(
        url: URL, info: ClipInfo, colour: ColourPlan, manual: ManualAdjustment, size: SizeSetting, detail: DetailLevel,
        stabilisation: Double? = nil, remaster: Bool = ClipSettings.default.remaster, fullQuality: Bool = false
    ) {
        self.url = url
        self.info = info
        self.colour = colour
        self.manual = manual
        self.size = size
        self.detail = detail
        self.stabilisation = stabilisation
        self.remaster = remaster
        self.fullQuality = fullQuality
    }

    var motionKey: MotionKey {
        MotionKey(url: url, scan: info.scan, shape: info.shape)
    }

    var configuration: EngineConfiguration {
        engineConfiguration(fullQuality: fullQuality)
    }

    var stillConfiguration: EngineConfiguration {
        engineConfiguration(fullQuality: true)
    }

    var rendersFullQualityStill: Bool {
        remaster && !fullQuality
    }

    private func engineConfiguration(fullQuality: Bool) -> EngineConfiguration {
        EngineConfiguration(
            source: info.raster,
            output: OutputSizing.size(raster: info.raster, shape: info.shape, setting: fullQuality ? size : .original),
            scan: info.scan, tenBit: false, detail: detail, draft: !fullQuality, remaster: remaster)
    }
}

struct MotionKey: Equatable {
    var url: URL
    var scan: ScanType
    var shape: DisplayShape
}

final class StabilisationSource: @unchecked Sendable {
    private let lock = NSLock()
    private var plan = StabilisationPlan.off

    func update(_ next: StabilisationPlan) {
        lock.withLock { plan = next }
    }

    func correction(at time: Rational) -> FrameCorrection? {
        lock.withLock { plan.correction(at: time.seconds) }
    }
}

public struct PreviewSinks: @unchecked Sendable {
    public let processed: AVSampleBufferVideoRenderer
    public let original: AVSampleBufferVideoRenderer
    public let audio: AVSampleBufferAudioRenderer

    public init(
        processed: AVSampleBufferVideoRenderer, original: AVSampleBufferVideoRenderer, audio: AVSampleBufferAudioRenderer
    ) {
        self.processed = processed
        self.original = original
        self.audio = audio
    }
}
