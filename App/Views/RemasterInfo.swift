// SPDX-License-Identifier: AGPL-3.0-only

import SwiftUI

struct RemasterInfo: View {
    var body: some View {
        SettingInfo(
            title: "About Remaster",
            explanation: String(
                localized:
                    "Remaster combines neighbouring frames to calm colour speckle and bring back fine detail. Detail shows in exports and in a paused preview."
            ),
            clipSummary: nil)
    }
}
