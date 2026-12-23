// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import Testing

@testable import TemperlineMedia

private actor Order {
    private(set) var ids: [UUID] = []

    func add(_ id: UUID) {
        ids.append(id)
    }
}

struct AnalysisGateTests {
    @Test func preferredClipJumpsTheQueue() async throws {
        let gate = AnalysisGate(limit: 1)
        let order = Order()
        let waiting = [UUID(), UUID(), UUID()]
        await gate.acquire(for: UUID())
        var tasks: [Task<Void, Never>] = []
        for id in waiting {
            tasks.append(Task {
                await gate.acquire(for: id)
                await order.add(id)
                await gate.release()
            })
            try await Task.sleep(for: .milliseconds(50))
        }
        await gate.prefer(waiting[2])
        await gate.release()
        for task in tasks { await task.value }
        #expect(await order.ids == [waiting[2], waiting[0], waiting[1]])
    }
}
