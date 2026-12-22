// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

@testable import TemperlineMPEG

enum Fixtures {
    static let ffmpeg = ["/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg", "/usr/bin/ffmpeg"]
        .first { FileManager.default.isExecutableFile(atPath: $0) }

    static var available: Bool { ffmpeg != nil }

    static let directory: URL = {
        let url = FileManager.default.temporaryDirectory.appending(path: "temperline-mpeg-\(UUID().uuidString)")
        try? FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        return url
    }()

    static func run(_ arguments: [String]) throws {
        guard let ffmpeg else { throw MediaError.unreadable }
        let process = Process()
        process.executableURL = URL(filePath: ffmpeg)
        process.arguments = ["-v", "error", "-y"] + arguments
        try process.run()
        process.waitUntilExit()
        if process.terminationStatus != 0 { throw MediaError.unreadable }
    }

    static func clip(_ name: String, encoder: [String], audio: [String] = [], seconds: Int = 2) throws -> URL {
        let url = directory.appending(path: "\(name).mpg")
        try run([
            "-f", "lavfi", "-i", "testsrc2=size=720x576:rate=50:duration=\(seconds)",
            "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000:duration=\(seconds)", "-ac", "2",
            "-vf", "tinterlace=interleave_top,fieldorder=tff", "-pix_fmt", "yuv420p",
        ] + encoder + audio + [url.path])
        return url
    }

    static func referenceFrames(_ url: URL) throws -> [[UInt8]] {
        let raw = url.deletingPathExtension().appendingPathExtension("yuv")
        try run(["-i", url.path, "-map", "0:v", "-pix_fmt", "yuv420p", "-fps_mode", "passthrough", "-f", "rawvideo", raw.path])
        let data = try Data(contentsOf: raw)
        let size = 720 * 576 * 3 / 2
        return (0..<(data.count / size)).map { Array(data[($0 * size)..<(($0 + 1) * size)]) }
    }

    static func decodedFrames(_ url: URL) throws -> [VideoFrame] {
        var reader = try VideoReader(url: url)
        var frames: [VideoFrame] = []
        while let frame = try reader.next() { frames.append(frame) }
        return frames
    }
}
