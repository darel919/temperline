// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public enum ThermalLevel: Int, Sendable, Equatable, Comparable, CaseIterable, Codable {
    case nominal
    case fair
    case serious
    case critical

    public init(_ state: ProcessInfo.ThermalState) {
        switch state {
        case .nominal: self = .nominal
        case .fair: self = .fair
        case .serious: self = .serious
        case .critical: self = .critical
        @unknown default: self = .fair
        }
    }

    public static func < (lhs: ThermalLevel, rhs: ThermalLevel) -> Bool {
        lhs.rawValue < rhs.rawValue
    }
}

public enum MemoryPressure: Int, Sendable, Equatable, Comparable, CaseIterable, Codable {
    case normal
    case warning
    case critical

    public static func < (lhs: MemoryPressure, rhs: MemoryPressure) -> Bool {
        lhs.rawValue < rhs.rawValue
    }
}

public enum PreviewActivity: String, Sendable, Equatable, Codable {
    case paused
    case playing
    case droppingFrames
}

public struct GovernorSignals: Sendable, Equatable, Codable {
    public var thermal: ThermalLevel
    public var memory: MemoryPressure
    public var lowPowerMode: Bool
    public var preview: PreviewActivity
    public var totalFramesPerSecond: Double
    public var diskHasRoom: Bool

    public init(
        thermal: ThermalLevel = .nominal,
        memory: MemoryPressure = .normal,
        lowPowerMode: Bool = false,
        preview: PreviewActivity = .paused,
        totalFramesPerSecond: Double = 0,
        diskHasRoom: Bool = true
    ) {
        self.thermal = thermal
        self.memory = memory
        self.lowPowerMode = lowPowerMode
        self.preview = preview
        self.totalFramesPerSecond = totalFramesPerSecond
        self.diskHasRoom = diskHasRoom
    }
}
