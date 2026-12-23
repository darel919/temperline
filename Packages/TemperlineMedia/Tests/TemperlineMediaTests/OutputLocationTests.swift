// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import Testing

@testable import TemperlineMedia

struct OutputLocationTests {
    @Test func folderThatIsNotCreatedYetIsReachable() {
        let folder = FileManager.default.temporaryDirectory
            .appendingPathComponent(UUID().uuidString).appendingPathComponent("Converted")
        #expect(OutputLocation.isReachable(folder))
    }

    @Test func folderOnAMissingDriveIsNotReachable() {
        let folder = URL(fileURLWithPath: "/Volumes/\(UUID().uuidString)/Converted")
        #expect(!OutputLocation.isReachable(folder))
    }
}
