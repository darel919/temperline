// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineUpdate

enum BuildInfo {
    static let repository = "https://github.com/darel919/temperline"
    static let version = string("TemperlineVersion") ?? "unknown"
    static let build = string("CFBundleVersion").flatMap(Int.init) ?? 0
    static let isRelease = !version.hasSuffix("-dev") && version != "unknown"

    static var sourceURL: URL? {
        URL(string: isRelease ? "\(repository)/tree/v\(version)" : repository)
    }

    static var updateFeed: UpdateFeed? {
        guard let url = string("TemperlineUpdateFeed").flatMap(URL.init(string:)),
            let key = string("TemperlineUpdateKey").flatMap({ Data(base64Encoded: $0) })
        else { return nil }
        return UpdateFeed(url: url, publicKey: key)
    }

    private static func string(_ key: String) -> String? {
        Bundle.main.object(forInfoDictionaryKey: key) as? String
    }
}
