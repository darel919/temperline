// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import Testing
@testable import TemperlineMedia

@Suite("Split recordings")
struct SplitRecordingTests {
    @Test("Near-full neighbouring parts with continuing dates are grouped")
    func groupsClearEvidence() {
        let groups = SplitRecording.group([
            part("M2U00001.MPG", size: 2_000_000_000, hour: 10),
            part("M2U00002.MPG", size: 2_000_000_000, hour: 11),
            part("M2U00003.MPG", size: 500_000_000, hour: 12),
        ])
        #expect(groups.count == 1)
        #expect(groups[0].parts.count == 3)
        #expect(groups[0].isSplit)
        #expect(groups[0].totalSize == 4_500_000_000)
    }

    @Test("A part that isn't near full ends the recording")
    func stopsAtSmallPart() {
        let groups = SplitRecording.group([
            part("M2U00001.MPG", size: 2_000_000_000, hour: 10),
            part("M2U00002.MPG", size: 500_000_000, hour: 11),
            part("M2U00003.MPG", size: 2_000_000_000, hour: 12),
        ])
        #expect(groups.count == 2)
        #expect(groups[0].parts.count == 2)
        #expect(groups[1].parts.count == 1)
    }

    @Test("Gaps in the numbers keep files separate")
    func separatesNonNeighbouringNames() {
        let groups = SplitRecording.group([
            part("M2U00001.MPG", size: 2_000_000_000, hour: 10),
            part("M2U00003.MPG", size: 2_000_000_000, hour: 11),
        ])
        #expect(groups.count == 2)
    }

    @Test("Different formats keep files separate")
    func separatesDifferentFormats() {
        var second = part("M2U00002.MPG", size: 2_000_000_000, hour: 11)
        second = RecordingPart(
            url: second.url,
            size: second.size,
            modified: second.modified,
            formatSignature: "ntsc"
        )
        let groups = SplitRecording.group([
            part("M2U00001.MPG", size: 2_000_000_000, hour: 10),
            second,
        ])
        #expect(groups.count == 2)
    }

    @Test("Missing dates keep files separate")
    func separatesWithoutDates() {
        let groups = SplitRecording.group([
            RecordingPart(url: url("M2U00001.MPG"), size: 2_000_000_000, modified: nil, formatSignature: "pal"),
            RecordingPart(url: url("M2U00002.MPG"), size: 2_000_000_000, modified: nil, formatSignature: "pal"),
        ])
        #expect(groups.count == 2)
    }

    @Test("Dates going backwards keep files separate")
    func separatesBackwardsDates() {
        let groups = SplitRecording.group([
            part("M2U00001.MPG", size: 2_000_000_000, hour: 12),
            part("M2U00002.MPG", size: 2_000_000_000, hour: 11),
        ])
        #expect(groups.count == 2)
    }

    private func part(_ name: String, size: Int64, hour: Int) -> RecordingPart {
        RecordingPart(
            url: url(name),
            size: size,
            modified: makeDate(2012, 8, 3, hour: hour),
            formatSignature: "pal-720x576"
        )
    }

    private func url(_ name: String) -> URL {
        URL(fileURLWithPath: "/card/MP_ROOT/101PNV01/\(name)")
    }
}
