// SPDX-License-Identifier: AGPL-3.0-only

import SwiftUI

struct SettingsView: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        Form {
            Section("Cards") {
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
        }
        .formStyle(.grouped)
        .frame(width: 460)
        .padding(.vertical, 8)
    }
}
