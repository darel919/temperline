// SPDX-License-Identifier: AGPL-3.0-only

import SwiftUI

struct UpdateProgressSheet: View {
    var body: some View {
        VStack(spacing: 12) {
            ProgressView()
            Text("Installing the update…")
        }
        .padding(24)
        .frame(width: 280)
        .interactiveDismissDisabled()
        .presentationPreventsAppTermination(false)
    }
}
