// SPDX-License-Identifier: AGPL-3.0-only

enum SensorFilter {
    static let plausibleTemperatures: ClosedRange<Double> = 10...120
    static let plausibleGPUPercent: ClosedRange<Double> = 0...100

    static func temperature(_ celsius: Double?) -> Double? {
        plausible(celsius, in: plausibleTemperatures)
    }

    static func gpuPercent(_ percent: Double?) -> Double? {
        plausible(percent, in: plausibleGPUPercent)
    }

    static func isDieSensor(_ name: String) -> Bool {
        name.contains("tdie")
    }

    static func chipTemperature(_ celsiusValues: [Double]) -> Double? {
        let accepted = celsiusValues.compactMap { temperature($0) }
        guard !accepted.isEmpty else { return nil }
        return accepted.reduce(0, +) / Double(accepted.count)
    }

    private static func plausible(_ value: Double?, in range: ClosedRange<Double>) -> Double? {
        guard let value, range.contains(value) else { return nil }
        return value
    }
}
