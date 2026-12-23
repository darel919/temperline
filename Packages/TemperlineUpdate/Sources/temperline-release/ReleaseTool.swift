// SPDX-License-Identifier: AGPL-3.0-only

import CryptoKit
import Foundation
import TemperlineUpdate

enum ReleaseToolError: Error {
    case usage
    case missingSigningKey
    case keyMismatch
}

@main
enum ReleaseTool {
    static let usage = """
        temperline-release keygen
        temperline-release manifest <dmg> <version> <build> <download-url> <public-key> <output>
        The manifest command reads the private key from UPDATE_SIGNING_KEY.
        """

    static func main() throws {
        let arguments = Array(CommandLine.arguments.dropFirst())
        switch arguments.first {
        case "keygen":
            generateKey()
        case "manifest" where arguments.count == 7:
            try writeManifest(Array(arguments.dropFirst()))
        default:
            print(usage)
            throw ReleaseToolError.usage
        }
    }

    private static func generateKey() {
        let key = Curve25519.Signing.PrivateKey()
        print(key.rawRepresentation.base64EncodedString(), terminator: "")
        let publicKey = key.publicKey.rawRepresentation.base64EncodedString()
        FileHandle.standardError.write(Data("Public key: \(publicKey)\n".utf8))
    }

    private static func writeManifest(_ arguments: [String]) throws {
        guard let build = Int(arguments[2]), let download = URL(string: arguments[3]),
            let publicKey = Data(base64Encoded: arguments[4])
        else { throw ReleaseToolError.usage }
        guard let secret = ProcessInfo.processInfo.environment["UPDATE_SIGNING_KEY"],
            let raw = Data(base64Encoded: secret)
        else { throw ReleaseToolError.missingSigningKey }
        let key = try Curve25519.Signing.PrivateKey(rawRepresentation: raw)
        guard key.publicKey.rawRepresentation == publicKey else { throw ReleaseToolError.keyMismatch }
        let digest = try FileDigest.sha256(of: URL(fileURLWithPath: arguments[0]))
        let manifest = UpdateManifest(
            version: arguments[1], build: build, archive: download, size: digest.size, sha256: digest.hex)
        let signed = try SignedUpdateManifest(signing: manifest, with: key)
        try JSONEncoder().encode(signed).write(to: URL(fileURLWithPath: arguments[5]), options: .atomic)
    }
}
