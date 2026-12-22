// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineMPEG

enum Diagnostics {
    static func text(entries: [QueueEntry], issues: [String]) -> String {
        var lines: [String] = []
        let info = Bundle.main.infoDictionary
        let version = info?["CFBundleShortVersionString"] as? String ?? "1.0"
        let build = info?["CFBundleVersion"] as? String ?? "1"
        lines.append("Temperline \(version) (\(build))")
        lines.append("Mac: \(macModel())")
        lines.append("macOS: \(ProcessInfo.processInfo.operatingSystemVersionString)")
        lines.append("")
        lines.append("Clips: \(entries.count)")
        for entry in entries.prefix(40) {
            lines.append(clipFacts(entry))
        }
        if !issues.isEmpty {
            lines.append("")
            lines.append("Recent errors:")
            for issue in issues.suffix(5) {
                lines.append("- \(issue)")
            }
        }
        lines.append("")
        lines.append("No file names or folder paths are included.")
        return lines.joined(separator: "\n")
    }

    private static func clipFacts(_ entry: QueueEntry) -> String {
        guard let info = entry.info else {
            return "- clip: \(state(entry))"
        }
        let standard = info.raster.isPAL ? "PAL" : "NTSC"
        let shape = info.shape == .fourByThree ? "4:3" : "16:9"
        let scan: String
        switch info.scan {
        case .topFirst: scan = "top first"
        case .bottomFirst: scan = "bottom first"
        case .progressive: scan = "progressive"
        }
        let audio = info.audio.map { "\($0.codec.rawValue) \($0.channels)ch \($0.sampleRate)Hz" } ?? "no audio"
        return
            "- \(standard) \(info.raster.width)x\(info.raster.height) \(shape) \(scan) \(Formatters.frameRate(info.frameRate)) \(Formatters.duration(info.duration.seconds)) \(audio) \(state(entry))"
    }

    private static func state(_ entry: QueueEntry) -> String {
        switch entry.status {
        case .pending: "pending"
        case .running: "running"
        case .paused: "paused"
        case .finished: "finished"
        case .failed: "failed"
        case .cancelled: "cancelled"
        case .alreadyConverted: "already converted"
        }
    }

    static func macModel() -> String {
        var size = 0
        guard sysctlbyname("hw.model", nil, &size, nil, 0) == 0, size > 0 else { return "unknown" }
        var value = [CChar](repeating: 0, count: size)
        guard sysctlbyname("hw.model", &value, &size, nil, 0) == 0 else { return "unknown" }
        let bytes = value.prefix { $0 != 0 }.map { UInt8(bitPattern: $0) }
        return String(decoding: bytes, as: UTF8.self)
    }
}
