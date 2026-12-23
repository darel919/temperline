// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import TemperlineMPEG
import Testing

@testable import TemperlineAnalysis

struct StabilisationTests {
    private func textured(shiftX: Int, shiftY: Int) -> Plane {
        makePlane(width: 720, height: 576) { x, y in
            let u = Double(x - shiftX)
            let v = Double(y - shiftY)
            let value = 128 + 50 * sin(u * 0.061 + v * 0.017) + 40 * sin(v * 0.083 - u * 0.029)
                + 30 * sin((u + v) * 0.047)
            return UInt8(clamping: Int(value.rounded()))
        }
    }

    private func path(_ shifts: [(Int, Int)]) async -> CameraPath {
        var path = CameraPath(pixelAspect: 1)
        await path.add(shifts.enumerated().map { index, shift in
            CameraPath.Field(luma: textured(shiftX: shift.0, shiftY: shift.1), parity: nil, time: Double(index) / 25)
        })
        return path
    }

    @Test func shakeIsMeasuredAndCancelled() async throws {
        let shifts = (0..<40).map { index in (index % 2 == 0 ? 8 : -8, index % 2 == 0 ? -4 : 4) }
        let plan = StabilisationPlan(path: await path(shifts), strength: 100, displayAspect: 1.25)
        let first = try #require(plan.correction(at: 20.0 / 25))
        let second = try #require(plan.correction(at: 21.0 / 25))
        #expect(abs(Double(second.x - first.x) * 720 - 16) < 2)
        #expect(abs(Double(second.y - first.y) * 576 + 8) < 2)
        #expect(abs(first.zoom - 1.037) < 0.001)
    }

    @Test func correctionNeverLeavesTheCroppedPicture() async {
        let shifts = (0..<30).map { index in (index % 6 < 3 ? 36 : -36, 0) }
        let plan = StabilisationPlan(path: await path(shifts), strength: 100, displayAspect: 1.25)
        for index in 0..<30 {
            guard let correction = plan.correction(at: Double(index) / 25) else { continue }
            let margin = (1 - 1 / correction.zoom) / 2
            #expect(abs(correction.x) + abs(correction.angle) / (2 * 1.25) <= margin + 1e-5)
            #expect(abs(correction.y) + abs(correction.angle) * 1.25 / 2 <= margin + 1e-5)
        }
    }

    @Test(arguments: [(0, 44), (0, -44), (44, 0), (-44, 0)])
    func motionBeyondTheSearchWindowStaysInsideThePicture(shiftX: Int, shiftY: Int) async {
        let measured = await path([(0, 0), (shiftX, shiftY)])
        #expect(measured.times.count == 2)
    }

    @Test func shakeBiggerThanTheCropIsNeverMadeJerkier() async {
        let shifts = (0..<80).map { (index: Int) -> (Int, Int) in
            let phase: Double = Double(index) * 2 * Double.pi / 11
            let swing: Double = 24 * sin(phase)
            return (Int(swing.rounded()), 0)
        }
        let plan = StabilisationPlan(path: await path(shifts), strength: 100.0 / 3, displayAspect: 1.25)
        var steadied: [Double] = []
        for (index, shift) in shifts.enumerated() {
            let correction = plan.correction(at: Double(index) / 25)
            steadied.append(Double(shift.0) + Double(correction?.x ?? 0) * 720)
        }
        #expect(jerk(steadied) < 0.8 * jerk(shifts.map { Double($0.0) }))
    }

    private func jerk(_ positions: [Double]) -> Double {
        let changes = (1..<positions.count - 1).map { (index: Int) -> Double in
            let ahead: Double = positions[index + 1] - positions[index]
            let behind: Double = positions[index] - positions[index - 1]
            return ahead - behind
        }
        let squares: Double = changes.reduce(0) { (sum: Double, change: Double) -> Double in sum + change * change }
        return (squares / Double(changes.count)).squareRoot()
    }

    @Test func aFieldThatCannotBeMeasuredDoesNotStopThePan() async {
        var fields = (0..<20).map { index in
            CameraPath.Field(luma: textured(shiftX: index * 12, shiftY: 0), parity: nil, time: Double(index) / 25)
        }
        fields[10].luma = makePlane(width: 720, height: 576) { _, _ in 128 }
        var measured = CameraPath(pixelAspect: 1)
        await measured.add(fields)
        for index in 1..<20 {
            #expect(abs(Double(measured.x[index] - measured.x[index - 1]) * 720 - 12) < 2)
        }
    }

    @Test func aRunOfUnmeasuredFieldsDoesNotKinkThePanAfterIt() {
        let step = RigidMotion(shift: SIMD2(7.2, 0))
        let twoSteps = RigidMotion(shift: SIMD2(14.4, 0))
        var path = CameraPath(pixelAspect: 1)
        let size = SIMD2<Float>(720, 576)
        for (index, motions) in [[], [nil], [nil, nil], [step, twoSteps], [step, twoSteps]].enumerated() {
            path.append(motions, size: size, time: Double(index) / 25)
        }
        #expect(abs(path.x[3] - path.x[2] - 0.01) < 0.001)
        #expect(abs(path.x[4] - path.x[3] - 0.01) < 0.001)
    }

    @Test func shakeTheBlocksDisagreeOnIsLeftAsShot() throws {
        var path = CameraPath(pixelAspect: 1)
        let size = SIMD2<Float>(720, 576)
        for index in 0..<400 {
            let shift = SIMD2<Float>(index % 2 == 0 ? 4 : -4, 0)
            let motion = RigidMotion(shift: shift, support: index < 200 ? 0.9 : 0.2)
            path.append(index == 0 ? [] : [motion], size: size, time: Double(index) / 50)
        }
        let plan = StabilisationPlan(path: path, strength: 100, displayAspect: 1.25)
        let agreed = try #require(plan.correction(at: 2))
        let disputed = try #require(plan.correction(at: 6))
        #expect(abs(agreed.x) * 720 > 1)
        #expect(abs(disputed.x) * 720 < 0.1)
    }

    @Test func zeroStrengthChangesNothing() async {
        let plan = StabilisationPlan(path: await path([(0, 0), (4, 4)]), strength: 0, displayAspect: 1.25)
        #expect(plan.correction(at: 0) == nil)
    }
}
