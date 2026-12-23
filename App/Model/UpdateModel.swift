// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import Observation
import TemperlineUpdate

@MainActor
@Observable
final class UpdateModel {
    enum Phase {
        case idle
        case checking
        case installing
    }

    private static let automaticKey = "Temperline.AutomaticUpdateChecks"

    private(set) var phase = Phase.idle
    var automaticChecks = UserDefaults.standard.object(forKey: automaticKey) as? Bool ?? true {
        didSet { UserDefaults.standard.set(automaticChecks, forKey: Self.automaticKey) }
    }
    private var checkedAtLaunch = false

    var isInstalling: Bool { phase == .installing }
    var isIdle: Bool { phase == .idle }

    func checkAtLaunch(app: AppModel) async {
        guard !checkedAtLaunch else { return }
        checkedAtLaunch = true
        guard automaticChecks, BuildInfo.isRelease else { return }
        await check(app: app, userInitiated: false)
    }

    func check(app: AppModel, userInitiated: Bool) async {
        guard phase == .idle, let feed = BuildInfo.updateFeed else { return }
        phase = .checking
        defer { phase = .idle }
        do {
            guard let release = try await feed.newerRelease(than: BuildInfo.build) else {
                if userInitiated { showUpToDate() }
                return
            }
            guard confirmInstall(of: release) else { return }
            try await install(release, from: feed, app: app)
        } catch {
            app.recordIssue("update check or install failed: \(type(of: error))")
            if userInitiated || phase == .installing { showFailure(error) }
        }
    }

    private func install(_ release: UpdateManifest, from feed: UpdateFeed, app: AppModel) async throws {
        guard !app.hasRunningWork else { return showBusy() }
        guard let identifier = Bundle.main.bundleIdentifier else { throw UpdateError.invalidApplication }
        let installer = UpdateInstaller(application: Bundle.main.bundleURL, bundleIdentifier: identifier)
        phase = .installing
        let staged = try await installer.stage(release, from: feed)
        guard !app.hasRunningWork else {
            staged.discard()
            return showBusy()
        }
        app.saveQueueNow()
        try installer.apply(staged)
        do {
            try installer.relaunchAfterExit()
        } catch {
            app.recordIssue("relaunch after update failed: \(type(of: error))")
            return show(
                title: String(localized: "Update installed"),
                message: String(localized: "Quit Temperline and open it again to finish."))
        }
        NSApp.terminate(nil)
    }

    private func confirmInstall(of release: UpdateManifest) -> Bool {
        let alert = NSAlert()
        alert.messageText = String(localized: "A new version is available")
        alert.informativeText = String(
            localized: "Temperline \(release.version) can be installed now. You have \(BuildInfo.version).")
        alert.addButton(withTitle: String(localized: "Install and Relaunch"))
        alert.addButton(withTitle: String(localized: "Later"))
        return alert.runModal() == .alertFirstButtonReturn
    }

    private func showUpToDate() {
        show(
            title: String(localized: "You're up to date"),
            message: String(localized: "Temperline \(BuildInfo.version) is the newest version."))
    }

    private func showBusy() {
        show(
            title: String(localized: "Update not installed"),
            message: String(localized: "Wait for the conversion or card copy to finish, then check again."))
    }

    private func showFailure(_ error: Error) {
        show(title: String(localized: "Update not installed"), message: message(for: error))
    }

    private func message(for error: Error) -> String {
        switch error as? UpdateError {
        case .locationNotWritable:
            String(localized: "Move Temperline to the Applications folder, open it again, then check for updates.")
        case .untrustedManifest, .corruptArchive, .invalidApplication:
            String(localized: "The download didn't pass the security check, so nothing was changed.")
        case .feedUnavailable, .downloadFailed, .diskImageFailed, nil:
            String(localized: "Temperline couldn't get the update. Check your connection and try again.")
        }
    }

    private func show(title: String, message: String) {
        let alert = NSAlert()
        alert.messageText = title
        alert.informativeText = message
        alert.runModal()
    }
}
