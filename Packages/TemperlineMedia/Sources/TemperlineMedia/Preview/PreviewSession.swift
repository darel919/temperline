// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineRust

struct PreviewSession {
    let recording: RustRecording
    let player: RustPlayer
    private var pictures: PictureBuffers

    init(url: URL, isPAL: Bool) throws {
        recording = try RustRecording(urls: [url])
        player = try RustPlayer(recording)
        pictures = PictureBuffers(isPAL: isPAL)
    }

    func configure(_ source: PreviewSource) throws -> RustPlayerChange {
        try player.configure(
            analysis: source.analysis.engine, clip: RustClipSettings(source.settings),
            output: RustOutputSettings(size: source.size, detail: source.detail), fullQuality: source.fullQuality)
    }

    mutating func frames(_ side: RustPlayer.Side) throws -> [RenderedFrame] {
        try player.frames(side).enumerated().map { index, frame in
            let buffer = try pictures.make(width: frame.width, height: frame.height, tenBit: false)
            try player.copyFrame(side, index, into: buffer)
            return RenderedFrame(pixelBuffer: buffer, presentationTime: Rational(frame.time))
        }
    }
}
