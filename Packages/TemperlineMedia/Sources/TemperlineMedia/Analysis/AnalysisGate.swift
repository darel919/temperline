// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

public actor AnalysisGate {
    private struct Waiter {
        var id: UUID
        var continuation: CheckedContinuation<Void, Never>
    }

    private let limit: Int
    private var running = 0
    private var waiters: [Waiter] = []
    private var preferred: UUID?

    public init(limit: Int) {
        self.limit = limit
    }

    public func acquire(for id: UUID) async {
        if running < limit {
            running += 1
            return
        }
        await withCheckedContinuation { continuation in
            waiters.append(Waiter(id: id, continuation: continuation))
        }
    }

    public func prefer(_ id: UUID?) {
        preferred = id
    }

    public func release() {
        guard !waiters.isEmpty else {
            running = max(running - 1, 0)
            return
        }
        let next = waiters.firstIndex { $0.id == preferred } ?? waiters.startIndex
        waiters.remove(at: next).continuation.resume()
    }
}
