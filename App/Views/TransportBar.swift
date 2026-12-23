// SPDX-License-Identifier: AGPL-3.0-only

import SwiftUI

struct TransportBar: View {
    @Environment(AppModel.self) private var model
    @State private var scrubValue: Double?

    var body: some View {
        HStack(spacing: 12) {
            Button {
                model.togglePlayback()
            } label: {
                Image(systemName: model.isPlaying ? "pause.fill" : "play.fill")
                    .frame(width: 20)
            }
            .buttonStyle(.borderless)
            .disabled(model.previewLoadedURL == nil)
            .accessibilityLabel(model.isPlaying ? Text("Pause") : Text("Play"))

            TrimControls()

            Slider(
                value: Binding(
                    get: { scrubValue ?? model.playheadSeconds },
                    set: { scrubValue = $0 }),
                in: 0...max(model.previewDuration, 0.1)
            ) { editing in
                if !editing, let value = scrubValue {
                    model.seekPreview(to: value)
                    scrubValue = nil
                }
            }
            .accessibilityLabel("Preview position")
            .overlay(alignment: .bottom) {
                if let entry = model.selectedEntry, entry.item.settings.trim != nil, entry.duration > 0 {
                    TrimRangeBar(bounds: entry.trimBounds, duration: entry.duration)
                        .offset(y: 3)
                }
            }

            Text(model.playheadText)
                .font(.callout.monospacedDigit())
            Text("/ \(model.durationText)")
                .font(.callout.monospacedDigit())
                .foregroundStyle(.secondary)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
        .background(.bar)
    }
}
