// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import Testing

@testable import TemperlineMedia

private actor Order {
    private(set) var ids: [UUID] = []
    private var started: [UUID: Int] = [:]

    func attempt(_ id: UUID) -> Int {
        started[id, default: 0] += 1
        return started[id, default: 0]
    }

    func add(_ id: UUID) {
        ids.append(id)
    }

    func attempts(_ id: UUID) -> Int {
        started[id, default: 0]
    }
}

private func analyse(_ id: UUID, on gate: AnalysisGate, order: Order, slow: Bool = false) -> Task<Void, any Error> {
    Task {
        try await gate.run(for: id) {
            if await order.attempt(id) == 1, slow { try await Task.sleep(for: .seconds(1)) }
            await order.add(id)
        }
    }
}

struct AnalysisGateTests {
    @Test func clickedClipStartsAtOnceAndSelectionGoesNext() async throws {
        let gate = AnalysisGate(limit: 1)
        let order = Order()
        let background = UUID()
        let waiting = [UUID(), UUID(), UUID()]
        var tasks = [analyse(background, on: gate, order: order, slow: true)]
        for id in waiting {
            try await Task.sleep(for: .milliseconds(50))
            tasks.append(analyse(id, on: gate, order: order))
        }
        try await Task.sleep(for: .milliseconds(50))
        await gate.prefer([waiting[2], waiting[1]])
        for task in tasks { try await task.value }
        #expect(await order.ids == [waiting[2], waiting[1], background, waiting[0]])
        #expect(await order.attempts(background) == 2)
    }

    @Test func removedClipIsNotRestartedAndFreesItsSlot() async throws {
        let gate = AnalysisGate(limit: 1)
        let order = Order()
        let removed = UUID()
        let next = UUID()
        let first = analyse(removed, on: gate, order: order, slow: true)
        try await Task.sleep(for: .milliseconds(50))
        let second = analyse(next, on: gate, order: order)
        first.cancel()
        await #expect(throws: CancellationError.self) { try await first.value }
        try await second.value
        #expect(await order.ids == [next])
        #expect(await order.attempts(removed) == 1)
    }
}
