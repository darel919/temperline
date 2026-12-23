// SPDX-License-Identifier: AGPL-3.0-only

import SwiftUI

struct AutoColourInfo: View {
    let clipSummary: String?
    @State private var isShown = false

    private var explanation: String {
        String(
            localized:
                "Auto Colour looks at each shot and gives it one steady correction: it removes colour casts, sets black and white levels, and lifts dull contrast and colour, while protecting faces and scenes such as sunsets."
        )
    }

    var body: some View {
        Button("About Auto Colour", systemImage: "info.circle") {
            isShown.toggle()
        }
        .labelStyle(.iconOnly)
        .buttonStyle(.borderless)
        .foregroundStyle(.secondary)
        .help(clipSummary.map { "\(explanation)\n\n\($0)" } ?? explanation)
        .popover(isPresented: $isShown, arrowEdge: .leading) {
            VStack(alignment: .leading, spacing: 10) {
                Text(explanation)
                if let clipSummary {
                    Divider()
                    Text("This clip").font(.caption).foregroundStyle(.secondary)
                    Text(clipSummary)
                }
            }
            .font(.callout)
            .fixedSize(horizontal: false, vertical: true)
            .padding(14)
            .frame(width: 260)
        }
    }
}
