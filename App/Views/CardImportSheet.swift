// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import SwiftUI

struct CardImportSheet: View {
    @Environment(AppModel.self) private var model
    @FocusState private var nameFocused: Bool

    var body: some View {
        @Bindable var model = model
        VStack(alignment: .leading, spacing: 18) {
            HStack(spacing: 10) {
                Image(systemName: "sdcard")
                    .font(.title2)
                    .accessibilityHidden(true)
                Text(model.cardDetectionScope == .handycam ? "Handycam card found" : "Card found")
                    .font(.title2)
            }
            if model.cardSheet.scanning, model.cardSheet.recordingsToRead > 0 {
                ProgressView(
                    value: Double(model.cardSheet.recordingsRead), total: Double(model.cardSheet.recordingsToRead)
                ) {
                    Text(model.cardSheetProgressText)
                        .foregroundStyle(.secondary)
                        .monospacedDigit()
                }
            } else {
                HStack(spacing: 8) {
                    if model.cardSheet.scanning { ProgressView().controlSize(.small) }
                    Text(model.cardSheetSummaryText)
                        .foregroundStyle(.secondary)
                }
            }
            if model.cardSheet.scanFailed {
                Text("The card couldn't be read.")
                    .foregroundStyle(.red)
            }
            if !model.cardSheet.scanning, !model.cardSheet.scanFailed {
                if let newSummary = model.cardSheetNewSummary {
                    Text(newSummary).font(.callout)
                }
                Grid(alignment: .leading, horizontalSpacing: 12, verticalSpacing: 12) {
                    GridRow {
                        Text("Name")
                        TextField("Name", text: $model.cardSheet.name)
                            .focused($nameFocused)
                            .frame(maxWidth: 360)
                            .accessibilityLabel("Import name")
                    }
                    GridRow {
                        Text("Save in")
                        Button {
                            model.presentCardLocationChooser()
                        } label: {
                            HStack(spacing: 4) {
                                Image(systemName: "folder")
                                if let location = model.cardSheet.location {
                                    Text(Formatters.relativePath(location))
                                        .lineLimit(1)
                                        .truncationMode(.middle)
                                }
                            }
                        }
                        .buttonStyle(.borderless)
                        .accessibilityLabel("Choose where to save the import")
                    }
                }
                choiceRows
                if let warning = model.cardSheet.spaceWarning {
                    Text(warning)
                        .font(.caption)
                        .foregroundStyle(.orange)
                }
                Toggle("Remember this option", isOn: $model.cardSheet.remember)
                    .accessibilityHint("Temperline never formats a card by itself")
                Text("Next time, Temperline imports by itself. It never formats a card by itself.")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            HStack {
                Spacer()
                Button("Not Now") {
                    model.cardSheetShown = false
                }
                .keyboardShortcut(.cancelAction)
                Button("Continue") {
                    model.beginCardImport()
                }
                .buttonStyle(.borderedProminent)
                .disabled(!model.cardSheetCanContinue)
            }
        }
        .padding(24)
        .frame(width: 580, alignment: .leading)
        .onChange(of: model.cardSheet.nameReady) { _, ready in
            guard ready else { return }
            nameFocused = true
            Task { @MainActor in
                NSApp.sendAction(#selector(NSText.selectAll(_:)), to: nil, from: nil)
            }
        }
    }

    private var choiceRows: some View {
        VStack(alignment: .leading, spacing: 10) {
            choice(
                copyFirst: true,
                title: String(localized: "Copy to this Mac first"),
                note: String(
                    format: String(localized: "needs %@"),
                    Formatters.bytes(model.cardSheet.spaceNeeded)),
                detail: String(
                    localized:
                        "Keeps your originals safe. You can remove the card as soon as copying finishes."
                ),
                enabled: model.cardSheetHasEnoughSpace)
            choice(
                copyFirst: false,
                title: String(localized: "Convert straight from the card"),
                note: String(localized: "no extra space"),
                detail: String(localized: "Keep the card inserted until everything is done."),
                enabled: true)
        }
    }

    private func choice(
        copyFirst: Bool, title: String, note: String, detail: String, enabled: Bool
    ) -> some View {
        Button {
            if enabled { model.cardSheet.copyFirst = copyFirst }
        } label: {
            HStack(alignment: .top, spacing: 8) {
                Image(systemName: model.cardSheet.copyFirst == copyFirst ? "largecircle.fill.circle" : "circle")
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 2) {
                    HStack {
                        Text(title).fontWeight(.medium)
                        Spacer()
                        Text(note).foregroundStyle(.secondary)
                    }
                    Text(detail).font(.caption).foregroundStyle(.secondary)
                }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(!enabled)
        .accessibilityLabel(Text(title))
        .accessibilityHint(Text(detail))
        .accessibilityAddTraits(model.cardSheet.copyFirst == copyFirst ? [.isSelected] : [])
    }
}
