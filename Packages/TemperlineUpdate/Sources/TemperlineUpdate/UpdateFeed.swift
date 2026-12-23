// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

public struct UpdateFeed: Sendable {
    public var url: URL
    public var publicKey: Data

    public init(url: URL, publicKey: Data) {
        self.url = url
        self.publicKey = publicKey
    }

    public func newerRelease(than build: Int) async throws -> UpdateManifest? {
        let manifest = try await latestRelease()
        return manifest.build > build ? manifest : nil
    }

    public func download(_ manifest: UpdateManifest, to destination: URL) async throws {
        guard url.isFileURL || manifest.archive.scheme == "https" else { throw UpdateError.untrustedManifest }
        let (temporary, response) = try await Self.session.download(from: manifest.archive)
        defer { try? FileManager.default.removeItem(at: temporary) }
        guard Self.succeeded(response) else { throw UpdateError.downloadFailed }
        let digest = try FileDigest.sha256(of: temporary)
        guard digest.size == manifest.size, digest.hex == manifest.sha256 else { throw UpdateError.corruptArchive }
        try FileManager.default.moveItem(at: temporary, to: destination)
    }

    private func latestRelease() async throws -> UpdateManifest {
        let (data, response) = try await Self.session.data(from: url)
        guard Self.succeeded(response), data.count < 1 << 16 else { throw UpdateError.feedUnavailable }
        guard let signed = try? JSONDecoder().decode(SignedUpdateManifest.self, from: data) else {
            throw UpdateError.untrustedManifest
        }
        return try signed.verified(with: publicKey)
    }

    private static let session: URLSession = {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.requestCachePolicy = .reloadIgnoringLocalCacheData
        return URLSession(configuration: configuration)
    }()

    private static func succeeded(_ response: URLResponse) -> Bool {
        guard let http = response as? HTTPURLResponse else { return response.url?.isFileURL == true }
        return http.statusCode == 200
    }
}
