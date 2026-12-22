// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineAnalysis
import TemperlineMPEG

public struct PlannedShot: Sendable, Equatable, Codable {
    public var start: Double
    public var duration: Double
    public var correction: ShotCorrection
}

public struct ColourPlan: Sendable, Equatable, Codable {
    public var shots: [PlannedShot]

    public static let neutral = ColourPlan(shots: [])

    public func shot(at time: Double) -> PlannedShot? {
        shots.last { $0.start <= time } ?? shots.first
    }

    public func values(at time: Double) -> ColourValues {
        guard let shot = shot(at: time) else { return .identity }
        return shot.correction.values(at: max(0, time - shot.start), duration: shot.duration)
    }

    public var reason: ShotReason {
        shots.reduce(into: ShotReason()) { $0.formUnion($1.correction.reason) }
    }
}

public final class ColourTableSource: @unchecked Sendable {
    private let lock = NSLock()
    private var plan: ColourPlan
    private var manual: ManualAdjustment
    private var cached: (values: ColourValues, table: ColourTable)?

    public init(plan: ColourPlan, manual: ManualAdjustment) {
        self.plan = plan
        self.manual = manual
    }

    public func update(plan: ColourPlan? = nil, manual: ManualAdjustment? = nil) {
        lock.withLock {
            self.plan = plan ?? self.plan
            self.manual = manual ?? self.manual
            cached = nil
        }
    }

    public func table(at time: Rational) -> ColourTable {
        lock.withLock {
            let values = plan.values(at: time.seconds)
            if let cached, cached.values.isClose(to: values) { return cached.table }
            let table = ColourTable.bake(values: values, manual: manual)
            cached = (values, table)
            return table
        }
    }
}

extension ColourValues {
    func isClose(to other: ColourValues) -> Bool {
        let scalars = [black - other.black, white - other.white, gamma - other.gamma, contrast - other.contrast, colour - other.colour]
        let tints = [shadowTint - other.shadowTint, midTint - other.midTint, highlightTint - other.highlightTint]
        return scalars.allSatisfy { abs($0) < 0.001 } && tints.allSatisfy { abs($0.x) < 0.001 && abs($0.y) < 0.001 }
    }
}
