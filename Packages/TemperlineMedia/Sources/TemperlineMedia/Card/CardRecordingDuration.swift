// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineMPEG

extension CardInventory {
    private static let readers = 4

    public func recordingSeconds(progress: @Sendable (Int) async -> Void) async -> Double {
        await withTaskGroup(of: Double.self) { group in
            var waiting = recordings.makeIterator()
            func readNext() {
                guard let url = waiting.next()?.url else { return }
                group.addTask { (try? MediaFile(url: url))?.info.duration.seconds ?? 0 }
            }
            for _ in 0..<Self.readers { readNext() }
            var seconds = 0.0
            var done = 0
            for await value in group {
                seconds += value
                done += 1
                await progress(done)
                if Task.isCancelled { break }
                readNext()
            }
            return seconds
        }
    }
}
