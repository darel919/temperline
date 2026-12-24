// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

public actor AnalysisGate {
    private struct Waiter {
        var id: UUID
        var continuation: CheckedContinuation<Void, Never>
    }

    private struct Job {
        var id: UUID
        var stop: @Sendable () -> Void
        var stopped = false
    }

    private let limit: Int
    private var occupied = 0
    private var waiters: [Waiter] = []
    private var jobs: [Job] = []
    private var preference: [UUID] = []

    public init(limit: Int) {
        self.limit = limit
    }

    public func run<Value: Sendable>(
        for id: UUID, _ operation: @escaping @Sendable () async throws -> Value
    ) async throws -> Value {
        var resuming = false
        while true {
            await slot(for: id, aheadOfOthers: resuming)
            defer { vacate(id) }
            try Task.checkCancellation()
            let task = Task { try await operation() }
            jobs.append(Job(id: id) { task.cancel() })
            preemptForPrimary()
            do {
                return try await withTaskCancellationHandler {
                    try await task.value
                } onCancel: {
                    task.cancel()
                }
            } catch {
                try Task.checkCancellation()
                guard jobs.contains(where: { $0.id == id && $0.stopped }) else { throw error }
                resuming = true
            }
        }
    }

    public func prefer(_ ids: [UUID]) {
        let newest = Set(ids)
        preference = ids + preference.filter { !newest.contains($0) }
        preemptForPrimary()
    }

    private func slot(for id: UUID, aheadOfOthers: Bool) async {
        await withCheckedContinuation { continuation in
            let waiter = Waiter(id: id, continuation: continuation)
            waiters.insert(waiter, at: aheadOfOthers ? waiters.startIndex : waiters.endIndex)
            admit()
            preemptForPrimary()
        }
    }

    private func vacate(_ id: UUID) {
        jobs.removeAll { $0.id == id }
        occupied -= 1
        admit()
    }

    private func admit() {
        while occupied < limit,
            let next = waiters.indices.min(by: { rank(waiters[$0].id) < rank(waiters[$1].id) })
        {
            occupied += 1
            waiters.remove(at: next).continuation.resume()
        }
    }

    private func preemptForPrimary() {
        guard let primary = preference.first, waiters.contains(where: { $0.id == primary }),
            !jobs.contains(where: \.stopped),
            let victim = jobs.indices.reversed().max(by: { rank(jobs[$0].id) < rank(jobs[$1].id) })
        else { return }
        jobs[victim].stopped = true
        jobs[victim].stop()
    }

    private func rank(_ id: UUID) -> Int {
        preference.firstIndex(of: id) ?? preference.count
    }
}
