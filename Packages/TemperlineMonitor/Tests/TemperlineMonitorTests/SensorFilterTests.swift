// SPDX-License-Identifier: AGPL-3.0-only
import Testing
@testable import TemperlineMonitor

struct SensorFilterTests {
    @Test func hidesMissingOrAbsurdTemperatures() {
        #expect(SensorFilter.temperature(nil) == nil)
        #expect(SensorFilter.temperature(9.9) == nil)
        #expect(SensorFilter.temperature(120.1) == nil)
        #expect(SensorFilter.temperature(.nan) == nil)
        #expect(SensorFilter.temperature(.infinity) == nil)
        #expect(SensorFilter.temperature(10) == 10)
        #expect(SensorFilter.temperature(120) == 120)
    }

    @Test func hidesGPUPercentOutsideZeroToHundred() {
        #expect(SensorFilter.gpuPercent(nil) == nil)
        #expect(SensorFilter.gpuPercent(-0.5) == nil)
        #expect(SensorFilter.gpuPercent(100.5) == nil)
        #expect(SensorFilter.gpuPercent(.nan) == nil)
        #expect(SensorFilter.gpuPercent(0) == 0)
        #expect(SensorFilter.gpuPercent(100) == 100)
    }

    @Test func averagesOnlyPlausibleChipTemperatures() {
        #expect(SensorFilter.chipTemperature([60, 62, 999, -4]) == 61)
        #expect(SensorFilter.chipTemperature([999, .nan]) == nil)
        #expect(SensorFilter.chipTemperature([]) == nil)
    }

    @Test func recognisesDieSensorsByName() {
        #expect(SensorFilter.isDieSensor("PMU tdie1"))
        #expect(!SensorFilter.isDieSensor("gas gauge battery"))
    }
}
