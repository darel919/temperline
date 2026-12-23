// SPDX-License-Identifier: AGPL-3.0-only

import CryptoKit
import Foundation
import Testing

@testable import TemperlineUpdate

struct UpdateFeedTests {
    let key = Curve25519.Signing.PrivateKey()
    let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)

    func publish(build: Int, contents: Data, signedBy signer: Curve25519.Signing.PrivateKey) throws -> UpdateFeed {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let archive = folder.appendingPathComponent("release.dmg")
        try contents.write(to: archive)
        let digest = try FileDigest.sha256(of: archive)
        let manifest = UpdateManifest(
            version: "0.1.0", build: build, archive: archive, size: digest.size, sha256: digest.hex)
        let url = folder.appendingPathComponent("update.json")
        try JSONEncoder().encode(SignedUpdateManifest(signing: manifest, with: signer)).write(to: url)
        return UpdateFeed(url: url, publicKey: key.publicKey.rawRepresentation)
    }

    @Test func offersAndDownloadsOnlyNewerSignedReleases() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let feed = try publish(build: 8, contents: Data("release".utf8), signedBy: key)
        #expect(try await feed.newerRelease(than: 8) == nil)
        let manifest = try #require(try await feed.newerRelease(than: 7))
        let destination = folder.appendingPathComponent("downloaded.dmg")
        try await feed.download(manifest, to: destination)
        #expect(try Data(contentsOf: destination) == Data("release".utf8))
    }

    @Test func rejectsForeignSignatureAndSwappedArchive() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let forged = try publish(build: 8, contents: Data("release".utf8), signedBy: .init())
        await #expect(throws: UpdateError.untrustedManifest) { try await forged.newerRelease(than: 7) }
        let feed = try publish(build: 8, contents: Data("release".utf8), signedBy: key)
        let manifest = try #require(try await feed.newerRelease(than: 7))
        try Data("malware".utf8).write(to: manifest.archive)
        await #expect(throws: UpdateError.corruptArchive) {
            try await feed.download(manifest, to: folder.appendingPathComponent("downloaded.dmg"))
        }
    }
}
