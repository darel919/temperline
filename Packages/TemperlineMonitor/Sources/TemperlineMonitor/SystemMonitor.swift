// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

public actor SystemMonitor {
    private var cpu = CPUUsageMeter()
    private let sensors = UndocumentedSensors()
    private var lastCPUPercent = 0.0
    private var lastMemoryBytes: UInt64 = 0

    public init() {}

    public func sample() -> SystemReading {
        lastCPUPercent = cpu.percent() ?? lastCPUPercent
        lastMemoryBytes = MemoryFootprint.bytes() ?? lastMemoryBytes
        return SystemReading(
            cpuPercent: lastCPUPercent,
            memoryBytes: lastMemoryBytes,
            heat: HeatLevel(thermalState: ProcessInfo.processInfo.thermalState),
            gpuPercent: sensors.gpuPercent(),
            temperatureCelsius: sensors.temperatureCelsius()
        )
    }
}
