// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineMedia

extension AppModel {
    func pumpDirectBacklog() {
        guard isConverting, !cardSuspend else { return }
        while cardRunning.count < 2, !directBacklog.isEmpty {
            let id = directBacklog.removeFirst()
            guard let index = index(of: id) else { continue }
            guard FileManager.default.fileExists(atPath: entries[index].url.path) else {
                directBacklog.insert(id, at: 0)
                return
            }
            if case .paused = entries[index].status {
                entries[index].item.status = .pending
            }
            guard entries[index].isConvertible else { continue }
            cardRunning.insert(id)
            enqueue([entries[index]])
        }
    }

    func suspendForCardRemoval() {
        cardSuspend = true
        var suspended: Set<UUID> = []
        for index in entries.indices where isCardItem(entries[index].id) {
            let id = entries[index].id
            guard runItemIDs.contains(id) || directBacklog.contains(id) || cardRunning.contains(id)
            else { continue }
            switch entries[index].status {
            case .running, .paused:
                entries[index].item.status = .paused(.cardRemoved)
                entries[index].pauseReason = .cardRemoved
                suspended.insert(entries[index].id)
            case .pending, .cancelled:
                suspended.insert(entries[index].id)
            default:
                break
            }
        }
        cardSuspendedIDs.formUnion(suspended)
        let direct = entries.filter { suspended.contains($0.id) && isDirectCardItem($0.id) }
            .map(\.id)
        directBacklog = ordered(Set(directBacklog).union(direct))
        cardRunning.removeAll()
        Task { [weak self] in
            guard let self else { return }
            await self.batch?.stop()
            self.finishConversion()
        }
    }

    func suspendForOutputRemoval() {
        cardSuspend = true
        for index in entries.indices where entries[index].isActive {
            entries[index].item.status = .paused(.outputUnavailable)
            entries[index].pauseReason = .outputUnavailable
        }
        Task { [weak self] in
            guard let self else { return }
            await self.batch?.stop()
            self.finishConversion()
        }
    }

    func resumeCardConversion() {
        cardSuspend = false
        let candidates = cardSuspendedIDs.isEmpty
            ? Set(
                entries.filter {
                    if case .paused(.cardRemoved) = $0.status { return true }
                    return false
                }.map(\.id))
            : cardSuspendedIDs
        cardSuspendedIDs = []
        var resumable: [UUID] = []
        for id in ordered(candidates) {
            guard let index = index(of: id) else { continue }
            let base = location(for: id).outputBase ?? destination
            if FileManager.default.fileExists(atPath: base.path) {
                entries[index].item.status = .pending
                resumable.append(id)
            } else {
                entries[index].item.status = .paused(.outputUnavailable)
                entries[index].pauseReason = .outputUnavailable
                outputMissing = true
            }
        }
        guard !resumable.isEmpty else {
            if outputMissing { cardBanner = .outputMissing }
            return
        }
        let direct = resumable.filter { isDirectCardItem($0) }
        let others = resumable.filter { !isDirectCardItem($0) }
        isConverting = true
        finishedInRun = 0
        notificationSent = false
        if sleepPreventer == nil { sleepPreventer = SleepPreventer() }
        sleepPreventer?.start(reason: "Converting video")
        directBacklog = ordered(Set(directBacklog).union(direct))
        if !others.isEmpty {
            enqueue(entries.filter { others.contains($0.id) })
        }
        pumpDirectBacklog()
    }

    func ordered(_ ids: Set<UUID>) -> [UUID] {
        ids.sorted { (index(of: $0) ?? Int.max) < (index(of: $1) ?? Int.max) }
    }
}
