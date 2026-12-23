// SPDX-License-Identifier: AGPL-3.0-only

import SwiftUI
import TemperlineAnalysis

struct AutoColourChanges: View {
    let changes: [ColourChange]

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            if changes.isEmpty {
                Text("Auto Colour leaves this moment as it is.")
            } else {
                Text("Auto Colour is applying")
                Grid(alignment: .leading, horizontalSpacing: 10, verticalSpacing: 2) {
                    ForEach(changes, id: \.kind) { change in
                        GridRow {
                            Text(title(change.kind))
                            Text(Formatters.signedPercent(change.percent))
                                .monospacedDigit()
                                .gridColumnAlignment(.trailing)
                        }
                    }
                }
            }
        }
        .font(.caption)
        .foregroundStyle(.secondary)
        .accessibilityElement(children: .combine)
    }

    private func title(_ kind: ColourChange.Kind) -> LocalizedStringKey {
        switch kind {
        case .blacks: "Blacks"
        case .highlights: "Highlights"
        case .shadows: "Shadows"
        case .contrast: "Contrast"
        case .colour: "Colour"
        case .warmth: "Warmth"
        case .greenTint: "Green tint"
        case .magentaTint: "Magenta tint"
        }
    }
}
