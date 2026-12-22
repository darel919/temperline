// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import Foundation

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    weak var model: AppModel?
    private var pendingURLs: [URL] = []

    func attach(model: AppModel) {
        self.model = model
        guard !pendingURLs.isEmpty else { return }
        model.importURLs(pendingURLs)
        pendingURLs = []
    }

    func application(_ application: NSApplication, open urls: [URL]) {
        if let model {
            model.importURLs(urls)
        } else {
            pendingURLs += urls
        }
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        guard let model, model.isConverting || model.cardCopyTask != nil else {
            return .terminateNow
        }
        guard model.confirmQuitDuringWork() else { return .terminateCancel }
        model.saveQueueNow()
        Task { @MainActor in
            await model.stopCardWorkForQuit()
            await model.stopConversionForQuit()
            sender.reply(toApplicationShouldTerminate: true)
        }
        return .terminateLater
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        false
    }

    func applicationSupportsSecureRestorableState(_ app: NSApplication) -> Bool {
        true
    }
}
