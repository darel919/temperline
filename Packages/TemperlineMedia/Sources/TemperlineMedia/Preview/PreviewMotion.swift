// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineRust

struct PreviewMotion {
    struct Running {
        var key: MotionKey
        var id: UUID
        var task: Task<Void, Never>
    }

    var known: (key: MotionKey, motion: RustMotion)?
    var running: Running?

    static func analysis(
        of recording: RustRecording, source: PreviewSource, then finish: @escaping @Sendable (Result<RustMotion, any Error>) async -> Void
    ) -> Task<Void, Never> {
        let analysis = source.analysis.engine
        let settings = RustClipSettings(source.settings)
        return Task.detached(priority: .userInitiated) {
            let result: Result<RustMotion, any Error>
            do {
                let control = try RustControl()
                let motion = try await EngineWork.run(cancelling: control) {
                    try RustMotion.analyse(recording, analysis: analysis, clip: settings, control: control)
                }
                result = .success(motion)
            } catch {
                result = .failure(error)
            }
            await finish(result)
        }
    }

    mutating func cancel() -> Bool {
        guard let running else { return false }
        running.task.cancel()
        self.running = nil
        return true
    }
}
