// SPDX-License-Identifier: AGPL-3.0-only

import CryptoKit
import Foundation

public struct UpdateManifest: Codable, Equatable, Sendable {
    public var version: String
    public var build: Int
    public var archive: URL
    public var size: Int
    public var sha256: String

    public init(version: String, build: Int, archive: URL, size: Int, sha256: String) {
        self.version = version
        self.build = build
        self.archive = archive
        self.size = size
        self.sha256 = sha256
    }
}

public struct SignedUpdateManifest: Codable, Sendable {
    public var payload: Data
    public var signature: Data

    public init(signing manifest: UpdateManifest, with key: Curve25519.Signing.PrivateKey) throws {
        let encoder = JSONEncoder()
        encoder.outputFormatting = .sortedKeys
        payload = try encoder.encode(manifest)
        signature = try key.signature(for: payload)
    }

    public func verified(with publicKey: Data) throws -> UpdateManifest {
        let key = try Curve25519.Signing.PublicKey(rawRepresentation: publicKey)
        guard key.isValidSignature(signature, for: payload) else { throw UpdateError.untrustedManifest }
        return try JSONDecoder().decode(UpdateManifest.self, from: payload)
    }
}
