// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import Security

public struct StagedUpdate: Sendable {
    let application: URL
    let workspace: URL

    public func discard() {
        try? FileManager.default.removeItem(at: workspace)
    }
}

public struct UpdateInstaller: Sendable {
    public var application: URL
    public var bundleIdentifier: String

    public init(application: URL, bundleIdentifier: String) {
        self.application = application
        self.bundleIdentifier = bundleIdentifier
    }

    public var canReplaceApplication: Bool {
        !application.path.contains("/AppTranslocation/")
            && FileManager.default.isWritableFile(atPath: application.deletingLastPathComponent().path)
    }

    public func stage(_ manifest: UpdateManifest, from feed: UpdateFeed) async throws -> StagedUpdate {
        guard canReplaceApplication else { throw UpdateError.locationNotWritable }
        let workspace = try FileManager.default.url(
            for: .itemReplacementDirectory, in: .userDomainMask, appropriateFor: application, create: true)
        let staged = StagedUpdate(
            application: workspace.appendingPathComponent(application.lastPathComponent), workspace: workspace)
        do {
            let image = workspace.appendingPathComponent("update.dmg")
            try await feed.download(manifest, to: image)
            try await extract(image, to: staged)
            try validate(staged.application, expecting: manifest)
        } catch {
            staged.discard()
            throw error
        }
        return staged
    }

    public func apply(_ update: StagedUpdate) throws {
        defer { update.discard() }
        _ = try FileManager.default.replaceItemAt(application, withItemAt: update.application)
    }

    public func relaunchAfterExit() throws {
        let process = Process()
        process.executableURL = URL(fileURLWithPath: "/bin/sh")
        process.arguments = [
            "-c", "while kill -0 \"$1\" 2>/dev/null; do sleep 0.2; done; exec /usr/bin/open \"$2\"", "relaunch",
            String(ProcessInfo.processInfo.processIdentifier), application.path,
        ]
        try process.run()
    }

    private func extract(_ image: URL, to staged: StagedUpdate) async throws {
        try await DiskImage.withMounted(image, at: staged.workspace.appendingPathComponent("mount")) { volume in
            let source = volume.appendingPathComponent("Temperline.app")
            try FileManager.default.copyItem(at: source, to: staged.application)
        }
    }

    private func validate(_ candidate: URL, expecting manifest: UpdateManifest) throws {
        let info = NSDictionary(contentsOf: candidate.appendingPathComponent("Contents/Info.plist"))
        guard info?["CFBundleIdentifier"] as? String == bundleIdentifier,
            (info?["CFBundleVersion"] as? String).flatMap(Int.init) == manifest.build
        else { throw UpdateError.invalidApplication }
        var code: SecStaticCode?
        guard SecStaticCodeCreateWithPath(candidate as CFURL, [], &code) == errSecSuccess, let code,
            SecStaticCodeCheckValidity(code, SecCSFlags(rawValue: kSecCSCheckAllArchitectures), nil) == errSecSuccess
        else { throw UpdateError.invalidApplication }
    }
}
