// SPDX-License-Identifier: AGPL-3.0-only

import TemperlineMPEG

public enum FieldOrderDetector {
    public static let sampleLimit = 32
    public static let highConfidence = 0.6
    static let staticThreshold = 0.5

    public static func detect(frames: [VideoFrame], streamTopFieldFirst: Bool?) -> FieldOrderResult {
        let flagged = streamTopFieldFirst.map {
            FieldOrderResult(scan: $0 ? .topFirst : .bottomFirst, source: .stream, confidence: 0.5)
        }
        let pairs = sample(adjacentPairs(in: frames))
        let metrics = pairs.compactMap(FieldMetrics.measure)
        guard !metrics.isEmpty else {
            return flagged ?? FieldOrderResult(scan: .topFirst, source: .content, confidence: 0)
        }
        let content = verdict(for: metrics)
        guard let streamTopFieldFirst else {
            return FieldOrderResult(scan: content.scan, source: .content, confidence: content.confidence)
        }
        let flaggedScan: ScanType = streamTopFieldFirst ? .topFirst : .bottomFirst
        if content.confidence >= highConfidence, content.scan != flaggedScan {
            return FieldOrderResult(scan: content.scan, source: .content, confidence: content.confidence)
        }
        let agrees = content.scan == flaggedScan
        let confidence = agrees ? max(0.5, content.confidence) : 0.5
        return FieldOrderResult(scan: flaggedScan, source: .stream, confidence: confidence)
    }

    struct Verdict {
        var scan: ScanType
        var confidence: Double
    }

    static func verdict(for metrics: [FieldMetrics]) -> Verdict {
        var usable: [FieldMetrics] = []
        var progressiveVotes = 0
        var topVotes = 0
        var bottomVotes = 0
        var topMargin = 0.0
        var bottomMargin = 0.0
        var motion = 0.0
        for metric in metrics where metric.motion > staticThreshold {
            usable.append(metric)
            let margin = abs(metric.a - metric.b) / (metric.a + metric.b + 1e-9)
            if isProgressive(metric) {
                progressiveVotes += 1
            } else if metric.b < metric.a {
                topVotes += 1
                topMargin += margin
            } else {
                bottomVotes += 1
                bottomMargin += margin
            }
            motion += max(metric.a, metric.b)
        }
        guard !usable.isEmpty else {
            return Verdict(scan: .topFirst, confidence: 0)
        }
        let count = Double(usable.count)
        let progressiveShare = Double(progressiveVotes) / count
        if progressiveShare >= 0.75 {
            return Verdict(scan: .progressive, confidence: progressiveShare)
        }
        let scan: ScanType = bottomVotes > topVotes ? .bottomFirst : .topFirst
        let agreement = Double(abs(topVotes - bottomVotes)) / count
        let marginQuality = min(1, (topMargin + bottomMargin) / count * 4)
        let motionQuality = min(1, motion / count / 6)
        let confidence = agreement * max(0.3, marginQuality) * motionQuality * (1 - progressiveShare)
        return Verdict(scan: scan, confidence: confidence)
    }

    static func isProgressive(_ metric: FieldMetrics) -> Bool {
        let smallest = min(metric.a, metric.b)
        let largest = max(metric.a, metric.b)
        guard largest > 0 else { return false }
        let farBelow = metric.intra * 4 < smallest
        let balanced = abs(metric.a - metric.b) <= largest * 0.2
        return farBelow && balanced
    }

    static func adjacentPairs(in frames: [VideoFrame]) -> [(VideoFrame, VideoFrame)] {
        guard frames.count >= 2 else { return [] }
        var period: Rational?
        for index in 1..<frames.count {
            let delta = frames[index].presentationTime - frames[index - 1].presentationTime
            guard delta > .zero else { continue }
            if let current = period {
                if delta < current { period = delta }
            } else {
                period = delta
            }
        }
        guard let framePeriod = period else { return [] }
        var pairs: [(VideoFrame, VideoFrame)] = []
        for index in 1..<frames.count {
            let previous = frames[index - 1]
            let current = frames[index]
            guard !previous.isDamaged, !current.isDamaged else { continue }
            if current.presentationTime - previous.presentationTime == framePeriod {
                pairs.append((previous, current))
            }
        }
        return pairs
    }

    static func sample(_ pairs: [(VideoFrame, VideoFrame)]) -> [(VideoFrame, VideoFrame)] {
        guard pairs.count > sampleLimit else { return pairs }
        return (0..<sampleLimit).map { index in
            let position = Double(index) * Double(pairs.count - 1) / Double(sampleLimit - 1)
            return pairs[Int(position.rounded())]
        }
    }
}
