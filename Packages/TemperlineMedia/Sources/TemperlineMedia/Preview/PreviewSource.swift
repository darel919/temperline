// SPDX-License-Identifier: AGPL-3.0-only

import AVFoundation
import Foundation

public struct PreviewSource: Sendable {
    public var url: URL
    public var analysis: ClipAnalysis
    public var settings: ClipSettings
    public var size: SizeSetting
    public var detail: DetailLevel
    public var fullQuality: Bool

    public init(
        url: URL, analysis: ClipAnalysis, settings: ClipSettings = .default, size: SizeSetting, detail: DetailLevel,
        fullQuality: Bool = false
    ) {
        self.url = url
        self.analysis = analysis
        self.settings = settings
        self.size = size
        self.detail = detail
        self.fullQuality = fullQuality
    }

    var info: ClipInfo {
        settings.applied(to: analysis.info)
    }

    var motionKey: MotionKey {
        MotionKey(url: url, scan: info.scan, shape: info.shape)
    }

    var rendersFullQualityStill: Bool {
        settings.remaster && !fullQuality
    }
}

struct MotionKey: Equatable {
    var url: URL
    var scan: ScanType
    var shape: DisplayShape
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
