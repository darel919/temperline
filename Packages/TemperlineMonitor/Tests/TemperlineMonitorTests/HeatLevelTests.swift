// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import Testing
@testable import TemperlineMonitor

struct HeatLevelTests {
    @Test func mapsEachThermalStateToItsHeatLevel() {
        #expect(HeatLevel(thermalState: .nominal) == .cool)
        #expect(HeatLevel(thermalState: .fair) == .warm)
        #expect(HeatLevel(thermalState: .serious) == .hot)
        #expect(HeatLevel(thermalState: .critical) == .critical)
    }
}
