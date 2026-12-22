// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public enum HeatLevel: String, Sendable {
    case cool
    case warm
    case hot
    case critical

    public init(thermalState: ProcessInfo.ThermalState) {
        switch thermalState {
        case .nominal: self = .cool
        case .fair: self = .warm
        case .serious: self = .hot
        case .critical: self = .critical
        @unknown default: self = .critical
        }
    }
}
