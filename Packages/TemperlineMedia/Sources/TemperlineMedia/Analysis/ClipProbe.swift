// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineRust

extension ClipInfo {
    public static func read(_ url: URL) throws -> ClipInfo {
        try EngineWork.translated { ClipInfo(try RustRecording.probe(url)) }
    }

    public static func probe(_ url: URL) async throws -> ClipInfo {
        try await EngineWork.run(qos: .utility) { try read(url) }
    }
}
