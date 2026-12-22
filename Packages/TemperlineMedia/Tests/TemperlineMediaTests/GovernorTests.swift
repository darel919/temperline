// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import Testing
@testable import TemperlineMedia

@Suite("Governor")
struct GovernorTests {
    @Test("It starts at one, waits for calm, and keeps a clip that raises throughput")
    func rampsUp() {
        var history = GovernorHistory(now: 0, target: 1)
        var decision = step(&history, GovernorSignals(totalFramesPerSecond: 100), at: 10)
        #expect(decision.target == 1)
        #expect(decision.reason == GovernorReason.waitingForCalm)
        decision = step(&history, GovernorSignals(totalFramesPerSecond: 100), at: 30)
        #expect(decision.target == 2)
        decision = step(&history, GovernorSignals(totalFramesPerSecond: 130), at: 40)
        #expect(decision.reason == GovernorReason.speedupSucceeded)
        #expect(history.target == 2)
        decision = step(&history, GovernorSignals(totalFramesPerSecond: 130), at: 60)
        #expect(decision.target == 3)
    }

    @Test("A clip that does not raise throughput by 15% is removed and remembered")
    func rejectsWeakSpeedup() {
        var history = GovernorHistory(now: 0, target: 1)
        _ = step(&history, GovernorSignals(totalFramesPerSecond: 100), at: 30)
        #expect(history.target == 2)
        let decision = step(&history, GovernorSignals(totalFramesPerSecond: 110), at: 40)
        #expect(decision.reason == GovernorReason.speedupRejected)
        #expect(decision.target == 1)
        #expect(history.throughputLimit == 1)
        let later = step(&history, GovernorSignals(totalFramesPerSecond: 100), at: 100)
        #expect(later.target == 1)
        #expect(later.reason == GovernorReason.atLimit)
    }

    @Test("It never goes above four clips")
    func capsAtFour() {
        var history = GovernorHistory(now: 0, target: 1)
        var fps = 100.0
        for time in stride(from: 30.0, through: 300, by: 30) {
            _ = step(&history, GovernorSignals(totalFramesPerSecond: fps), at: time)
            fps *= 1.3
        }
        #expect(history.target == 4)
        let decision = step(&history, GovernorSignals(totalFramesPerSecond: fps), at: 400)
        #expect(decision.reason == GovernorReason.atLimit)
        #expect(decision.target == 4)
    }

    @Test("Serious heat backs off to one, critical heat pauses all, and fair heat resumes one")
    func thermalSequence() {
        var history = GovernorHistory(now: 0, target: 4, lastChange: 0, bestFPS: 220)
        var decision = step(&history, GovernorSignals(thermal: .serious, totalFramesPerSecond: 220), at: 10)
        #expect(decision.target == 1)
        #expect(decision.reason == GovernorReason.thermalSerious)
        decision = step(&history, GovernorSignals(thermal: .critical, totalFramesPerSecond: 220), at: 11)
        #expect(decision.target == 0)
        #expect(decision.pausesEverything)
        decision = step(&history, GovernorSignals(thermal: .fair, totalFramesPerSecond: 0), at: 12)
        #expect(decision.target == 1)
        #expect(history.target == 1)
    }

    @Test("Fair heat holds instead of adding")
    func fairHeatHolds() {
        var history = GovernorHistory(now: 0, target: 2, lastChange: 0)
        let decision = step(&history, GovernorSignals(thermal: .fair, totalFramesPerSecond: 200), at: 100)
        #expect(decision.target == 2)
        #expect(decision.reason == GovernorReason.thermalHold)
    }

    @Test("Memory pressure removes a clip, and critical pressure goes to one")
    func memorySequence() {
        var history = GovernorHistory(now: 0, target: 4, lastChange: 0)
        var decision = step(&history, GovernorSignals(memory: .warning), at: 10)
        #expect(decision.target == 3)
        #expect(decision.reason == GovernorReason.memoryWarning)
        decision = step(&history, GovernorSignals(memory: .critical), at: 11)
        #expect(decision.target == 1)
        #expect(decision.reason == GovernorReason.memoryCritical)
    }

    @Test("Low Power Mode goes to one clip")
    func lowPower() {
        var history = GovernorHistory(now: 0, target: 4, lastChange: 0)
        let decision = step(&history, GovernorSignals(lowPowerMode: true), at: 10)
        #expect(decision.target == 1)
        #expect(decision.reason == GovernorReason.lowPower)
    }

    @Test("A playing preview holds, and a dropping preview removes a clip")
    func previewSequence() {
        var history = GovernorHistory(now: 0, target: 3, lastChange: 0)
        var decision = step(&history, GovernorSignals(preview: .playing), at: 100)
        #expect(decision.target == 3)
        #expect(decision.reason == GovernorReason.steady)
        decision = step(&history, GovernorSignals(preview: .droppingFrames), at: 101)
        #expect(decision.target == 2)
        #expect(decision.reason == GovernorReason.previewDropping)
    }

    @Test("A sustained 15% speed drop removes a clip after ten seconds")
    func throughputDrop() {
        var history = GovernorHistory(now: 0, target: 3, lastChange: 0, bestFPS: 200)
        var decision = step(&history, GovernorSignals(totalFramesPerSecond: 100), at: 5)
        #expect(decision.target == 3)
        decision = step(&history, GovernorSignals(totalFramesPerSecond: 100), at: 15)
        #expect(decision.target == 2)
        #expect(decision.reason == GovernorReason.throughputDrop)
    }

    @Test("After a backoff it waits 30 seconds before adding again")
    func noRapidSwinging() {
        var history = GovernorHistory(now: 0, target: 4, lastChange: 0, bestFPS: 200)
        _ = step(&history, GovernorSignals(memory: .warning, totalFramesPerSecond: 200), at: 100)
        #expect(history.target == 3)
        var decision = step(&history, GovernorSignals(totalFramesPerSecond: 200), at: 110)
        #expect(decision.reason == GovernorReason.waitingForCalm)
        decision = step(&history, GovernorSignals(totalFramesPerSecond: 200), at: 129)
        #expect(decision.target == 3)
        decision = step(&history, GovernorSignals(totalFramesPerSecond: 200), at: 130)
        #expect(decision.target == 4)
    }

    @Test("The newest clips pause first")
    func newestPausesFirst() {
        let running = ["oldest", "older", "newer", "newest"]
        #expect(Governor.clipsToPause(running: running, target: 2) == ["newest", "newer"])
        #expect(Governor.clipsToPause(running: running, target: 4).isEmpty)
        #expect(Governor.clipsToPause(running: running, target: 0) == ["newest", "newer", "older", "oldest"])
    }

    @Test("No clip keeps running without disk room")
    func diskRoom() {
        var history = GovernorHistory(now: 0, target: 1, lastChange: 0)
        let decision = step(&history, GovernorSignals(diskHasRoom: false), at: 100)
        #expect(decision.target == 0)
        #expect(decision.reason == GovernorReason.diskFull)
        let resumed = step(&history, GovernorSignals(diskHasRoom: true), at: 101)
        #expect(resumed.target == 1)
    }

    @discardableResult
    private func step(
        _ history: inout GovernorHistory,
        _ signals: GovernorSignals,
        at now: TimeInterval
    ) -> GovernorDecision {
        history.now = now
        let decision = Governor.decide(signals: signals, history: history)
        history = Governor.applying(decision, signals: signals, to: history, at: now)
        return decision
    }
}
