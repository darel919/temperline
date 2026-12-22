// SPDX-License-Identifier: AGPL-3.0-only
import Testing
@testable import TemperlineMonitor

struct SystemHistoryTests {
    @Test func keepsTheNewestSixtyReadingsInOrder() {
        var history = SystemHistory()
        for index in 0..<(SystemHistory.capacity + 1) {
            history.append(reading(cpuPercent: Double(index)))
        }
        #expect(history.readings.count == 60)
        #expect(history.readings.first?.cpuPercent == 1)
        #expect(history.readings.last?.cpuPercent == 60)
    }

    private func reading(cpuPercent: Double) -> SystemReading {
        SystemReading(
            cpuPercent: cpuPercent,
            memoryBytes: 0,
            heat: .cool,
            gpuPercent: nil,
            temperatureCelsius: nil
        )
    }
}
