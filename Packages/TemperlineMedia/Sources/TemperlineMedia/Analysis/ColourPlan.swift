// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineAnalysis
import TemperlineMPEG

public struct PlannedShot: Sendable, Equatable, Codable {
    public var start: Double
    public var duration: Double
    public var correction: ShotCorrection
    public var continuous = false

    func values(at time: Double) -> ColourValues {
        correction.values(at: max(0, time - start), duration: duration)
    }
}

public struct ColourPlan: Sendable, Equatable, Codable {
    public var shots: [PlannedShot]

    public static let neutral = ColourPlan(shots: [])

    private static let shotBlend = 2.0

    public func values(at time: Double) -> ColourValues {
        guard let first = shots.first else { return .identity }
        var result = first.values(at: time)
        var previousStart = first.start
        for shot in shots.dropFirst() {
            let lower = shot.continuous ? max(shot.start - Self.shotBlend / 2, previousStart) : shot.start
            if time < lower { break }
            let share = shot.continuous ? (time - lower) / Self.shotBlend : 1
            result = result.blended(with: shot.values(at: time), amount: ShotCorrection.smooth(share))
            previousStart = shot.start
        }
        return result
    }

    public var reason: ShotReason {
        let combined = shots.reduce(into: ShotReason()) { $0.formUnion($1.correction.reason) }
        let casts: ShotReason = [.removedGreenTint, .removedMagentaTint, .removedWarmCast, .removedCoolCast]
        return combined.isDisjoint(with: casts) ? combined : combined.subtracting(.noCastFound)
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
        let levels = [black - other.black, white - other.white]
        let scalars = [gamma - other.gamma, contrast - other.contrast, colour - other.colour]
        let tints = [shadowTint - other.shadowTint, midTint - other.midTint, highlightTint - other.highlightTint]
        return levels.allSatisfy { abs($0) < 0.5 } && scalars.allSatisfy { abs($0) < 0.003 } && tints.allSatisfy { abs($0.x) < 0.001 && abs($0.y) < 0.001 }
    }
}
