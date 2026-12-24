// SPDX-License-Identifier: AGPL-3.0-only

import SwiftUI
import TemperlineMedia

struct InspectorView: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        if let entry = model.selectedEntry {
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    header(entry)
                    Group {
                        fieldOrder(entry)
                        shape(entry)
                        stabilisationSection(entry)
                        colourSection(entry)
                    }
                    .disabled(entry.analysis == nil)
                    details(entry)
                }
                .padding(16)
            }
        } else {
            ContentUnavailableView(
                "No Clip Selected", systemImage: "slider.horizontal.3",
                description: Text("Select a clip to adjust it."))
        }
    }

    private func header(_ entry: QueueEntry) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(entry.url.lastPathComponent)
                .font(.headline)
                .lineLimit(1)
                .truncationMode(.middle)
            let facts = model.standardAndShape(for: entry)
            if !facts.isEmpty {
                Text(facts).font(.caption).foregroundStyle(.secondary)
            }
        }
    }

    private func fieldOrder(_ entry: QueueEntry) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text("Field order").font(.caption).foregroundStyle(.secondary)
            Picker(
                "Field order",
                selection: setting(\.fieldOrder)
            ) {
                Text(
                    String(
                        format: String(localized: "Automatic (%@)"),
                        model.detectedFieldOrderText(for: entry))
                ).tag(ClipSettings.FieldOrder.automatic)
                Text("Top first").tag(ClipSettings.FieldOrder.topFirst)
                Text("Bottom first").tag(ClipSettings.FieldOrder.bottomFirst)
            }
            .labelsHidden()
            .accessibilityLabel("Field order")
            if entry.info?.scanSource == .content {
                Text("Read from the picture")
                    .font(.caption2)
                    .foregroundStyle(.secondary)
            }
        }
    }

    private func shape(_ entry: QueueEntry) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text("Shape").font(.caption).foregroundStyle(.secondary)
            Picker("Shape", selection: setting(\.shape)) {
                Text(
                    String(
                        format: String(localized: "Automatic (%@)"),
                        model.detectedShapeText(for: entry))
                ).tag(ClipSettings.Shape.automatic)
                Text("4:3").tag(ClipSettings.Shape.fourByThree)
                Text("16:9").tag(ClipSettings.Shape.sixteenByNine)
            }
            .labelsHidden()
            .accessibilityLabel("Shape")
        }
    }

    private func stabilisationSection(_ entry: QueueEntry) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            Toggle(
                "Stabilise",
                isOn: Binding(
                    get: { entry.item.settings.stabilisation != nil },
                    set: { model.setSetting(\.stabilisation, to: $0 ? ClipSettings.defaultStabilisation : nil) }))
            if let strength = entry.item.settings.stabilisation {
                SettingSlider(
                    title: String(localized: "Strength"), value: strength,
                    range: 1...100, defaultValue: ClipSettings.defaultStabilisation, display: Formatters.percent
                ) { model.setSetting(\.stabilisation, to: $0) }
                Text(
                    model.previewStabilising
                        ? "Measuring camera shake…" : "Steadies the picture by cropping its edges."
                )
                .font(.caption)
                .foregroundStyle(.secondary)
            }
        }
    }

    private func colourSection(_ entry: QueueEntry) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 6) {
                Toggle("Auto Colour", isOn: setting(\.autoColour))
                    .accessibilityLabel("Auto Colour")
                AutoColourInfo(clipSummary: model.reasonText(for: entry))
            }
            if entry.item.settings.autoColour, let analysis = entry.analysis {
                AutoColourChanges(
                    changes: analysis.changes(at: model.playheadSeconds, amount: entry.item.settings.amount))
            }
            HStack(spacing: 6) {
                Toggle("Remaster", isOn: setting(\.remaster))
                    .accessibilityLabel("Remaster")
                RemasterInfo()
            }
            SettingSlider(
                title: String(localized: "Amount"), value: entry.item.settings.amount,
                range: 0...150, defaultValue: 100, display: Formatters.percent
            ) { model.setSetting(\.amount, to: $0) }
            SettingSlider(
                title: String(localized: "Brightness"), value: entry.item.settings.brightness,
                range: -100...100, defaultValue: 0, display: Formatters.signedPercent
            ) { model.setSetting(\.brightness, to: $0) }
            SettingSlider(
                title: String(localized: "Contrast"), value: entry.item.settings.contrast,
                range: -100...100, defaultValue: 0, display: Formatters.signedPercent
            ) { model.setSetting(\.contrast, to: $0) }
            SettingSlider(
                title: String(localized: "Warmth"), value: entry.item.settings.warmth,
                range: -100...100, defaultValue: 0, display: Formatters.signedPercent
            ) { model.setSetting(\.warmth, to: $0) }
            SettingSlider(
                title: String(localized: "Colour"), value: entry.item.settings.colour,
                range: -100...100, defaultValue: 0, display: Formatters.signedPercent
            ) { model.setSetting(\.colour, to: $0) }
            HistogramView(histogram: model.histogram, original: model.histogramOriginal)
            Button("Copy colour to selected clips") {
                model.copyColourToSelected()
            }
            .disabled(model.selection.count < 2)
            .accessibilityHint("Applies this clip's colour settings to the other selected clips")
        }
    }

    private func details(_ entry: QueueEntry) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("Details").font(.caption).foregroundStyle(.secondary)
            if let info = entry.info {
                Grid(alignment: .leading, horizontalSpacing: 10, verticalSpacing: 5) {
                    fact("Source size", Formatters.raster(info.raster))
                    fact("Frame rate", Formatters.frameRate(info.frameRate))
                    fact(
                        "Audio",
                        info.audio == nil
                            ? String(localized: "No audio")
                            : Formatters.audio(info.audio) + " · " + String(localized: "copied"))
                    fact("Output size", model.outputSizeText(for: entry))
                    fact("Output frame rate", model.outputFrameRateText(for: entry))
                    if let date = model.recordedDate(for: entry) {
                        fact("Recorded", date.formatted(date: .abbreviated, time: .omitted))
                        if model.recordedDateIsImplausible(for: entry) {
                            Text("The recording date looks wrong. Check the camera clock.")
                                .font(.caption2)
                                .foregroundStyle(.orange)
                        }
                    }
                }
            } else {
                Text("…").foregroundStyle(.secondary)
            }
        }
    }

    private func fact(_ label: String, _ value: String) -> some View {
        GridRow {
            Text(label).foregroundStyle(.secondary)
            Text(value).monospacedDigit()
        }
        .font(.callout)
    }

    private func setting<Value>(_ keyPath: WritableKeyPath<ClipSettings, Value>) -> Binding<Value> {
        Binding(
            get: { (model.selectedEntry?.item.settings ?? .default)[keyPath: keyPath] },
            set: { model.setSetting(keyPath, to: $0) })
    }
}

struct SettingSlider: View {
    let title: String
    let value: Double
    let range: ClosedRange<Double>
    let defaultValue: Double
    let display: (Double) -> String
    let onChange: (Double) -> Void
    @State private var draft = 0.0

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack {
                Text(title)
                Spacer()
                Text(display(value))
                    .monospacedDigit()
                    .foregroundStyle(.secondary)
            }
            .font(.callout)
            Slider(value: $draft, in: range)
                .onAppear { draft = value }
                .onChange(of: draft) { _, newValue in
                    if newValue != value { onChange(newValue) }
                }
                .onChange(of: value) { _, newValue in
                    if newValue != draft { draft = newValue }
                }
                .simultaneousGesture(
                    TapGesture(count: 2).onEnded {
                        draft = defaultValue
                        onChange(defaultValue)
                    }
                )
                .accessibilityLabel(Text(title))
                .accessibilityValue(Text(display(value)))
                .accessibilityHint(Text("Double-click to reset"))
        }
    }
}
