// SPDX-License-Identifier: AGPL-3.0-only

import SwiftUI
import TemperlineAnalysis
import TemperlineEngine
import TemperlineMedia

struct BottomBar: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        @Bindable var model = model
        HStack(spacing: 14) {
            Picker("Format", selection: $model.outputSettings.format) {
                Text("HEVC (.mp4)").tag(VideoFormat.hevc)
                Text("H.264 (.mp4)").tag(VideoFormat.h264)
            }
            .fixedSize()
            .accessibilityLabel("Format")

            Picker("Size", selection: $model.outputSettings.size) {
                Text("Original").tag(SizeSetting.original)
                Text("720p").tag(SizeSetting.hd720)
                Text("1080p").tag(SizeSetting.hd1080)
            }
            .fixedSize()
            .accessibilityLabel("Size")

            Picker("Detail", selection: $model.outputSettings.detail) {
                Text("Off").tag(DetailLevel.off)
                Text("Natural").tag(DetailLevel.natural)
                Text("Crisp").tag(DetailLevel.crisp)
            }
            .fixedSize()
            .accessibilityLabel("Detail")

            Text("To:")
                .foregroundStyle(.secondary)
            Button {
                model.presentDestinationChooser()
            } label: {
                Text(Formatters.relativePath(model.destination))
                    .lineLimit(1)
                    .truncationMode(.middle)
            }
            .buttonStyle(.borderless)
            .accessibilityLabel("Output folder")

            Spacer(minLength: 8)

            Text(model.estimateText)
                .font(.caption.monospacedDigit())
                .foregroundStyle(.secondary)
                .lineLimit(1)

            if model.isConverting {
                ProgressView(value: model.totalFraction)
                    .frame(width: 90)
                    .accessibilityLabel("Overall progress")
                Button("Stop") {
                    model.stopConversion()
                }
                .keyboardShortcut(".", modifiers: .command)
                .accessibilityLabel("Stop converting")
            } else {
                Button {
                    model.convertScope()
                } label: {
                    Text(convertTitle)
                }
                .buttonStyle(.borderedProminent)
                .keyboardShortcut(.return, modifiers: .command)
                .disabled(!model.canConvert)
                .accessibilityLabel(Text(convertTitle))
            }
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
        .background(.bar)
    }

    private var convertTitle: String {
        let targets = model.conversionTargets
        let count = Int64(targets.count)
        if targets.contains(where: \.isRepeatable) {
            return String(format: String(localized: "Convert Again (%lld)"), count)
        }
        if !model.selection.isEmpty {
            return String(format: String(localized: "Convert Selected (%lld)"), count)
        }
        return String(format: String(localized: "Convert All (%lld)"), count)
    }
}
