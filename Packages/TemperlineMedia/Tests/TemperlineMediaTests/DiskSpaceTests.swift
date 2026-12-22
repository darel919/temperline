// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import Testing
@testable import TemperlineMedia

@Suite("Disk space")
struct DiskSpaceTests {
    @Test("A small need passes and an impossible one is refused")
    func checksSpace() throws {
        let temp = try TempDirectory()
        defer { temp.cleanup() }
        #expect(DiskSpace.available(at: temp.url) != nil)
        try DiskSpace.require(1, at: temp.url)
        #expect(throws: DiskSpaceError.self) {
            try DiskSpace.require(Int64.max, at: temp.url)
        }
    }

    @Test("Sizes are formatted for people")
    func formatsSizes() {
        #expect(!DiskSpace.format(1_000_000_000).isEmpty)
        #expect(!DiskSpace.format(-1).isEmpty)
    }

    @Test("A nearly full disk is reported as no room")
    func reportsFullDisk() {
        let directory = URL(fileURLWithPath: "/tmp/out")
        #expect(
            !BatchConverter.diskHasRoom(
                in: [directory], capacity: { _ in 1 }, reserve: BatchConverter.diskReserve))
        #expect(
            BatchConverter.diskHasRoom(
                in: [directory], capacity: { _ in Int64.max }, reserve: BatchConverter.diskReserve))
        #expect(
            BatchConverter.diskHasRoom(
                in: [directory], capacity: { _ in nil }, reserve: BatchConverter.diskReserve))
    }
}
