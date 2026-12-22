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
}
