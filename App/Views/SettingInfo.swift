// SPDX-License-Identifier: AGPL-3.0-only

import SwiftUI

struct SettingInfo: View {
    let title: LocalizedStringKey
    let explanation: String
    let clipSummary: String?
    @State private var isShown = false

    var body: some View {
        Button(title, systemImage: "info.circle") {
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
