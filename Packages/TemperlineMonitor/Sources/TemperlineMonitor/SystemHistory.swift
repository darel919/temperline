// SPDX-License-Identifier: AGPL-3.0-only

public struct SystemHistory: Sendable, Equatable {
    public static let capacity = 60

    public private(set) var readings: [SystemReading] = []

    public init() {}

    public mutating func append(_ reading: SystemReading) {
        readings.append(reading)
        let overflow = readings.count - Self.capacity
        if overflow > 0 {
            readings.removeFirst(overflow)
        }
    }
}
