// SPDX-License-Identifier: AGPL-3.0-only

public enum VideoFormat: String, Sendable, Codable, CaseIterable {
    case hevc
    case h264
}

public enum SizeSetting: String, Sendable, Codable, CaseIterable {
    case original
    case hd720
    case hd1080
}

public enum DetailLevel: String, Sendable, Codable, CaseIterable {
    case off
    case natural
    case crisp
}

public struct OutputSettings: Sendable, Equatable, Codable {
    public var format: VideoFormat
    public var size: SizeSetting
    public var detail: DetailLevel

    public init(format: VideoFormat = .hevc, size: SizeSetting = .hd720, detail: DetailLevel = .natural) {
        self.format = format
        self.size = size
        self.detail = detail
    }
}

extension ClipSettings {
    func applied(to info: ClipInfo) -> ClipInfo {
        var result = info
        switch fieldOrder {
        case .automatic: break
        case .topFirst: (result.scan, result.scanSource) = (.topFirst, .user)
        case .bottomFirst: (result.scan, result.scanSource) = (.bottomFirst, .user)
        }
        switch shape {
        case .automatic: break
        case .fourByThree: result.shape = .fourByThree
        case .sixteenByNine: result.shape = .sixteenByNine
        }
        return result
    }
}
