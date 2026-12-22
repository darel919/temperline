// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public enum GovernorReason: String, Sendable, Equatable, Codable {
    case steady
    case added
    case atLimit
    case waitingForCalm
    case thermalHold
    case diskFull
    case thermalSerious
    case thermalCritical
    case memoryWarning
    case memoryCritical
    case lowPower
    case previewDropping
    case throughputDrop
    case speedupSucceeded
    case speedupRejected
}

public struct GovernorDecision: Sendable, Equatable {
    public let target: Int
    public let reason: GovernorReason

    public init(target: Int, reason: GovernorReason) {
        self.target = target
        self.reason = reason
    }

    public var pausesEverything: Bool { target == 0 }
}

public struct GovernorHistory: Sendable, Equatable, Codable {
    public var now: TimeInterval
    public var target: Int
    public var lastChange: TimeInterval
    public var baselineFPS: Double
    public var bestFPS: Double
    public var throughputLimit: Int?
    public var slowSince: TimeInterval?
    public var pendingSince: TimeInterval?

    public init(
        now: TimeInterval = 0,
        target: Int = 1,
        lastChange: TimeInterval = 0,
        baselineFPS: Double = 0,
        bestFPS: Double = 0,
        throughputLimit: Int? = nil,
        slowSince: TimeInterval? = nil,
        pendingSince: TimeInterval? = nil
    ) {
        self.now = now
        self.target = target
        self.lastChange = lastChange
        self.baselineFPS = baselineFPS
        self.bestFPS = bestFPS
        self.throughputLimit = throughputLimit
        self.slowSince = slowSince
        self.pendingSince = pendingSince
    }
}

public enum Governor {
    public static let maximumClips = 4
    public static let calmInterval: TimeInterval = 30
    public static let evaluationInterval: TimeInterval = 10
    public static let speedupMargin = 1.15
    public static let slowFraction = 0.85

    public static func decide(
        signals: GovernorSignals,
        history: GovernorHistory
    ) -> GovernorDecision {
        let current = min(max(history.target, 0), maximumClips)
        if current == 0 { return resumeDecision(signals: signals) }
        if signals.thermal == .critical {
            return GovernorDecision(target: 0, reason: .thermalCritical)
        }
        if let backoff = immediateBackoff(signals: signals, current: current) { return backoff }
        if let speed = speedDecision(signals: signals, history: history, current: current) {
            return speed
        }
        if !signals.diskHasRoom {
            return GovernorDecision(target: current, reason: .diskFull)
        }
        if signals.thermal == .fair {
            return GovernorDecision(target: current, reason: .thermalHold)
        }
        let limit = history.throughputLimit ?? maximumClips
        guard current < limit else {
            return GovernorDecision(target: current, reason: .atLimit)
        }
        guard canAdd(signals: signals, history: history) else {
            return GovernorDecision(target: current, reason: .steady)
        }
        guard history.now - history.lastChange >= calmInterval else {
            return GovernorDecision(target: current, reason: .waitingForCalm)
        }
        return GovernorDecision(target: current + 1, reason: .added)
    }

    public static func clipsToPause<ID>(running: [ID], target: Int) -> [ID] {
        let keep = min(max(target, 0), running.count)
        return Array(running.dropFirst(keep).reversed())
    }

    public static func applying(
        _ decision: GovernorDecision,
        signals: GovernorSignals,
        to history: GovernorHistory,
        at now: TimeInterval
    ) -> GovernorHistory {
        var next = history
        next.now = now
        if signals.totalFramesPerSecond > next.bestFPS {
            next.bestFPS = signals.totalFramesPerSecond
        }
        if next.bestFPS > 0, signals.totalFramesPerSecond < next.bestFPS * slowFraction {
            if next.slowSince == nil { next.slowSince = now }
        } else {
            next.slowSince = nil
        }
        apply(decision, signals: signals, from: history, to: &next, at: now)
        next.target = decision.target
        return next
    }

    private static func apply(
        _ decision: GovernorDecision,
        signals: GovernorSignals,
        from history: GovernorHistory,
        to next: inout GovernorHistory,
        at now: TimeInterval
    ) {
        switch decision.reason {
        case .added:
            next.lastChange = now
            if history.target == 0 {
                next.bestFPS = 0
                next.slowSince = nil
            }
            if decision.target > history.target, decision.target >= 2 {
                next.baselineFPS = signals.totalFramesPerSecond
                next.pendingSince = now
            }
        case .speedupSucceeded:
            next.pendingSince = nil
        case .speedupRejected:
            next.throughputLimit = decision.target
            next.pendingSince = nil
            next.lastChange = now
            next.bestFPS = signals.totalFramesPerSecond
            next.slowSince = nil
        case .throughputDrop, .previewDropping, .memoryWarning, .memoryCritical,
             .lowPower, .thermalSerious, .thermalCritical:
            next.pendingSince = nil
            next.lastChange = now
            next.bestFPS = signals.totalFramesPerSecond
            next.slowSince = nil
        default:
            break
        }
    }

    private static func resumeDecision(signals: GovernorSignals) -> GovernorDecision {
        let canResume = signals.thermal <= .fair
            && !signals.lowPowerMode
            && signals.memory != .critical
            && signals.diskHasRoom
        if canResume { return GovernorDecision(target: 1, reason: .added) }
        return GovernorDecision(
            target: 0,
            reason: signals.thermal == .critical ? .thermalCritical : .steady
        )
    }

    private static func immediateBackoff(
        signals: GovernorSignals,
        current: Int
    ) -> GovernorDecision? {
        var target = current
        var reason = GovernorReason.steady
        func consider(_ candidate: Int, _ candidateReason: GovernorReason) {
            guard candidate < target else { return }
            target = candidate
            reason = candidateReason
        }
        if signals.thermal == .serious { consider(1, .thermalSerious) }
        if signals.memory == .critical { consider(1, .memoryCritical) }
        if signals.lowPowerMode { consider(1, .lowPower) }
        if signals.memory == .warning { consider(max(1, current - 1), .memoryWarning) }
        if signals.preview == .droppingFrames {
            consider(max(1, current - 1), .previewDropping)
        }
        guard target < current else { return nil }
        return GovernorDecision(target: target, reason: reason)
    }

    private static func speedDecision(
        signals: GovernorSignals,
        history: GovernorHistory,
        current: Int
    ) -> GovernorDecision? {
        if let pending = history.pendingSince, history.now - pending >= evaluationInterval {
            if history.baselineFPS > 0,
               signals.totalFramesPerSecond < history.baselineFPS * speedupMargin {
                return GovernorDecision(target: max(1, current - 1), reason: .speedupRejected)
            }
            return GovernorDecision(target: current, reason: .speedupSucceeded)
        }
        guard current > 1,
              history.bestFPS > 0,
              signals.totalFramesPerSecond < history.bestFPS * slowFraction,
              let slowSince = history.slowSince,
              history.now - slowSince >= evaluationInterval
        else { return nil }
        return GovernorDecision(target: max(1, current - 1), reason: .throughputDrop)
    }

    private static func canAdd(signals: GovernorSignals, history: GovernorHistory) -> Bool {
        signals.thermal == .nominal
            && signals.memory == .normal
            && !signals.lowPowerMode
            && signals.preview == .paused
            && history.pendingSince == nil
    }
}
