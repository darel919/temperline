// SPDX-License-Identifier: AGPL-3.0-only

import SwiftUI

struct AutoColourInfo: View {
    let clipSummary: String?

    var body: some View {
        SettingInfo(
            title: "About Auto Colour",
            explanation: String(
                localized:
                    "Auto Colour gives each shot a steady correction that eases to new values when the light changes: it removes colour casts, sets black and white levels, and lifts dull contrast and colour, while protecting faces and scenes such as sunsets."
            ),
            clipSummary: clipSummary)
    }
}
