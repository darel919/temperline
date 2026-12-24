// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineMedia

enum Formatters {
    static func duration(_ seconds: Double) -> String {
        let total = max(Int((seconds.isFinite ? seconds : 0).rounded()), 0)
        let hours = total / 3600
        let minutes = (total % 3600) / 60
        let remaining = total % 60
        if hours > 0 {
            return String(format: "%d:%02d:%02d", hours, minutes, remaining)
        }
        return String(format: "%d:%02d", minutes, remaining)
    }

    static func bytes(_ count: Int64) -> String {
        ByteCountFormatter.string(fromByteCount: max(count, 0), countStyle: .file)
    }

    static func percent(_ value: Double) -> String {
        "\(Int((value.isFinite ? value : 0).rounded()))%"
    }

    static func signedPercent(_ value: Double) -> String {
        let rounded = Int(value.rounded())
        if rounded > 0 { return "+\(rounded)%" }
        return "\(rounded)%"
    }

    static func framesPerSecond(_ value: Double) -> String {
        "\(Int(value.rounded())) fps"
    }

    static func standard(_ info: ClipInfo) -> String {
        info.raster.isPAL ? "PAL" : "NTSC"
    }

    static func shape(_ shape: DisplayShape) -> String {
        shape == .fourByThree ? "4:3" : "16:9"
    }

    static func scan(_ scan: ScanType) -> String {
        switch scan {
        case .topFirst: String(localized: "Top field first")
        case .bottomFirst: String(localized: "Bottom field first")
        case .progressive: String(localized: "Progressive")
        }
    }

    static func raster(_ raster: Raster) -> String {
        "\(raster.width) × \(raster.height)"
    }

    static func frameRate(_ rate: Rational) -> String {
        let value = rate.seconds
        if abs(value - value.rounded()) < 0.001 {
            return "\(Int(value.rounded())) fps"
        }
        return String(format: "%.2f fps", value)
    }

    static func audio(_ audio: AudioInfo?) -> String {
        guard let audio else { return String(localized: "No audio") }
        let codec: String
        switch audio.codec {
        case .ac3: codec = "Dolby Digital"
        case .mpegLayer2: codec = "MPEG Layer II"
        case .lpcm: codec = "PCM"
        }
        let channels = audio.channels == 1 ? "1.0" : "\(audio.channels).0"
        let rate = audio.sampleRate % 1000 == 0
            ? "\(audio.sampleRate / 1000) kHz" : String(format: "%.1f kHz", Double(audio.sampleRate) / 1000)
        return "\(codec) \(channels) · \(rate)"
    }

    static func relativePath(_ url: URL) -> String {
        let home = FileManager.default.homeDirectoryForCurrentUser.path
        let path = url.path
        guard path.hasPrefix(home) else { return path }
        return "~" + path.dropFirst(home.count)
    }
}
