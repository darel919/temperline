// SPDX-License-Identifier: AGPL-3.0-only

import SwiftUI

struct TemperlineCommands: Commands {
    let model: AppModel

    var body: some Commands {
        CommandGroup(replacing: .appInfo) {
            Button("About Temperline") {
                model.showAboutPanel()
            }
            Button("Check for Updates…") {
                Task { await model.updates.check(app: model, userInitiated: true) }
            }
            .disabled(!model.updates.isIdle)
        }
        CommandGroup(after: .newItem) {
            Button("Add Files…") {
                model.presentAddFiles()
            }
            .keyboardShortcut("i")
            Button("Import Folder…") {
                model.presentImportFolder()
            }
            .keyboardShortcut("o", modifiers: [.command, .shift])
        }
        CommandMenu("Conversion") {
            Button("Convert") {
                model.convertScope()
            }
            .keyboardShortcut(.return, modifiers: .command)
            .disabled(!model.canConvert)
            Button("Stop") {
                model.stopConversion()
            }
            .keyboardShortcut(".", modifiers: .command)
            .disabled(!model.isConverting)
        }
        CommandGroup(after: .toolbar) {
            Button("Show Inspector") {
                model.inspectorShown.toggle()
            }
            .keyboardShortcut("i", modifiers: [.command, .option])
        }
        CommandGroup(after: .pasteboard) {
            Button("Remove Selected Clips") {
                model.removeSelected()
            }
            .disabled(model.selection.isEmpty)
            Button("Deselect All") {
                model.selection = []
            }
            .keyboardShortcut("a", modifiers: [.command, .shift])
            .disabled(model.selection.isEmpty)
        }
        CommandGroup(replacing: .help) {
            Button("Copy Diagnostics") {
                model.copyDiagnostics()
            }
        }
    }
}
