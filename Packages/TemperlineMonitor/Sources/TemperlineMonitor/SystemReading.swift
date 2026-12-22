// SPDX-License-Identifier: AGPL-3.0-only

public struct SystemReading: Sendable, Equatable {
    public let cpuPercent: Double
    public let memoryBytes: UInt64
    public let heat: HeatLevel
    public let gpuPercent: Double?
    public let temperatureCelsius: Double?

    public init(
        cpuPercent: Double,
        memoryBytes: UInt64,
        heat: HeatLevel,
        gpuPercent: Double?,
        temperatureCelsius: Double?
    ) {
        self.cpuPercent = cpuPercent
        self.memoryBytes = memoryBytes
        self.heat = heat
        self.gpuPercent = gpuPercent
        self.temperatureCelsius = temperatureCelsius
    }
}
