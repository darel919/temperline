// SPDX-License-Identifier: AGPL-3.0-only

import SwiftUI

struct TrimControls: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        HStack(spacing: 8) {
            Button("Mark In", systemImage: "arrow.right.to.line") {
                model.markIn()
            }
            .help("Mark in (I)")
            Button("Mark Out", systemImage: "arrow.left.to.line") {
                model.markOut()
            }
            .help("Mark out (O)")
            if let entry = model.selectedEntry, entry.item.settings.trim != nil {
                Text(range(entry.trimBounds))
                    .font(.caption.monospacedDigit())
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                Button("Clear Trim", systemImage: "xmark.circle") {
                    model.clearTrim()
                }
                .help("Clear trim")
            }
        }
        .labelStyle(.iconOnly)
        .buttonStyle(.borderless)
        .disabled(!model.canTrim)
    }

    private func range(_ bounds: ClosedRange<Double>) -> String {
        "\(Formatters.duration(bounds.lowerBound)) – \(Formatters.duration(bounds.upperBound))"
    }
}

struct TrimRangeBar: View {
    let bounds: ClosedRange<Double>
    let duration: Double

    var body: some View {
        GeometryReader { proxy in
            Capsule()
                .fill(.tint)
                .frame(width: max(proxy.size.width * (bounds.upperBound - bounds.lowerBound) / duration, 2))
                .offset(x: proxy.size.width * bounds.lowerBound / duration)
        }
        .frame(height: 3)
        .accessibilityHidden(true)
    }
}
