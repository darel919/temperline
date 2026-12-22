// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

@MainActor
final class SleepPreventer {
    private var token: NSObjectProtocol?

    var isActive: Bool { token != nil }

    func start(reason: String) {
        guard token == nil else { return }
        token = ProcessInfo.processInfo.beginActivity(
            options: [.idleSystemSleepDisabled, .userInitiated], reason: reason)
    }

    func stop() {
        guard let token else { return }
        ProcessInfo.processInfo.endActivity(token)
        self.token = nil
    }
}
