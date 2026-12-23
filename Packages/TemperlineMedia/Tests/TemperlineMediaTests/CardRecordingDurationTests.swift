// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import Testing

@testable import TemperlineMedia

private actor Reports {
    private(set) var counts: [Int] = []

    func add(_ count: Int) {
        counts.append(count)
    }
}

struct CardRecordingDurationTests {
    @Test func everyRecordingIsReportedEvenWhenUnreadable() async {
        let files = (0..<9).map { index in
            CardInventory.File(
                url: URL(fileURLWithPath: "/nonexistent/\(index).mpg"), relativePath: "\(index).mpg", size: 1,
                modified: nil)
        }
        let reports = Reports()
        let seconds = await CardInventory(recordings: files).recordingSeconds { await reports.add($0) }
        #expect(seconds == 0)
        #expect(await reports.counts == Array(1...9))
    }
}
