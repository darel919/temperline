// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineMedia

extension AppModel {
    var canTrim: Bool {
        guard let entry = selectedEntry else { return false }
        return previewLoadedURL == entry.url && !entry.isActive
    }

    func markIn() {
        editTrim { trim, _ in trim.markIn(at: playheadSeconds) }
    }

    func markOut() {
        editTrim { trim, entry in trim.markOut(through: playheadSeconds, period: 1 / outputRate(for: entry)) }
    }

    func clearTrim() {
        editTrim { trim, _ in trim = TrimRange() }
    }

    private func editTrim(_ change: (inout TrimRange, QueueEntry) -> Void) {
        guard canTrim, let entry = selectedEntry, let index = index(of: entry.id) else { return }
        var trim = entry.item.settings.trim ?? TrimRange()
        change(&trim, entry)
        entries[index].item.settings.trim = trim.isEmpty ? nil : trim
        scheduleQueueSave()
    }
}
