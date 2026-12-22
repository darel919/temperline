// SPDX-License-Identifier: AGPL-3.0-only
import Testing
@testable import TemperlineMonitor

struct SystemMonitorTests {
    @Test func realSampleReturnsSaneCPUAndMemory() async {
        let monitor = SystemMonitor()
        let reading = await monitor.sample()
        #expect((0...100).contains(reading.cpuPercent))
        #expect(reading.memoryBytes > 1_000_000)
    }

    @Test func undocumentedReadingsAreEitherNilOrPlausible() async {
        let reading = await SystemMonitor().sample()
        #expect(reading.temperatureCelsius.map { SensorFilter.plausibleTemperatures.contains($0) } ?? true)
        #expect(reading.gpuPercent.map { SensorFilter.plausibleGPUPercent.contains($0) } ?? true)
    }
}
