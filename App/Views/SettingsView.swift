// SPDX-License-Identifier: AGPL-3.0-only

import SwiftUI
import TemperlineMedia

struct SettingsView: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        @Bindable var model = model
        Form {
            Section("Preview") {
                Toggle("Full-quality preview", isOn: $model.fullQualityPreview)
                Text("When off, the preview is softer and renders faster. Converted files are not affected.")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            Section("Cards") {
                Picker(
                    "Detect",
                    selection: Binding(
                        get: { model.cardDetectionScope },
                        set: { model.setCardDetectionScope($0) })
                ) {
                    Text("Handycam cards only").tag(CardDetectionScope.handycam)
                    Text("Any SD card with video").tag(CardDetectionScope.anyCard)
                }
                Toggle(
                    "Ask what to do when a card is inserted",
                    isOn: Binding(
                        get: { model.preferences.askOnCardInsert },
                        set: { value in
                            model.updatePreferences { $0.askOnCardInsert = value }
                        }))
                if model.preferences.rememberCardOption && !model.preferences.askOnCardInsert {
                    Text("Temperline imports a card by itself, using the remembered choice.")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
            }
            Section("Updates") {
                @Bindable var updates = model.updates
                Toggle("Check for updates when Temperline opens", isOn: $updates.automaticChecks)
                LabeledContent("Version") {
                    Text(verbatim: BuildInfo.version)
                        .textSelection(.enabled)
                }
            }
        }
        .formStyle(.grouped)
        .frame(width: 460)
        .fixedSize(horizontal: false, vertical: true)
        .padding(.vertical, 8)
    }
}
