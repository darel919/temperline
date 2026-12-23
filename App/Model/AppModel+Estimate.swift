// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineMedia

extension AppModel {
    var estimatedVideoBitrate: Double {
        let base: Double
        switch outputSettings.format {
        case .hevc: base = 5_000_000
        case .h264: base = 10_000_000
        }
        let scale: Double
        switch outputSettings.size {
        case .original: scale = 0.55
        case .hd720: scale = 1
        case .hd1080: scale = 2
        }
        return base * scale + 256_000
    }

    func estimatedBytes(of items: [QueueEntry]) -> Int64 {
        Int64(items.reduce(0.0) { $0 + $1.outputDuration } * estimatedVideoBitrate / 8)
    }

    func outputRate(for entry: QueueEntry) -> Double {
        guard let info = entry.info else { return 50 }
        return info.scan == .progressive ? info.frameRate.seconds : info.frameRate.seconds * 2
    }

    var estimatedFrames: Double {
        estimatedEntries.reduce(0.0) { $0 + $1.outputDuration * outputRate(for: $1) }
    }

    var estimatedSeconds: Double {
        let rate = framesPerSecond > 1 ? framesPerSecond : 300
        return estimatedFrames / rate
    }

    var remainingSeconds: Double {
        guard isConverting, framesPerSecond > 1 else { return estimatedSeconds }
        return estimatedFrames * (1 - totalFraction) / framesPerSecond
    }

    var estimateText: String {
        guard !estimatedEntries.isEmpty else { return "" }
        let size = Formatters.bytes(estimatedBytes(of: estimatedEntries))
        let time = Formatters.duration(remainingSeconds)
        return String(format: String(localized: "About %@ · %@"), size, time)
    }

    var speedText: String? {
        guard framesPerSecond > 0.5 else { return nil }
        let reference = selectedEntry.map(outputRate(for:)) ?? 50
        let factor = framesPerSecond / max(reference, 1)
        let fps = Formatters.framesPerSecond(framesPerSecond)
        let factorText = String(format: "%.1f", factor)
        return String(format: String(localized: "%@, %@× real time"), fps, factorText)
    }
}
