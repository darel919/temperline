// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import Metal
import Testing
import TemperlineEngine
import TemperlineMPEG

@Suite(.enabled(if: MTLCreateSystemDefaultDevice() != nil))
struct DetailRecoveryTests {
    private static let size = Raster(width: 352, height: 288)
    private static let recorded = Raster(width: 264, height: 216)
    private static let fields = 20
    private static let scored = 6..<14

    private static func picture(_ raster: Raster, scene: (Double, Double) -> Double) -> [UInt8] {
        let footprint = Double(size.width) / Double(raster.width)
        let taps: [Double] = [0.125, 0.375, 0.625, 0.875]
        return (0..<raster.height).flatMap { (y: Int) -> [UInt8] in
            (0..<raster.width).map { (x: Int) -> UInt8 in
                var total: Double = 0
                for down in taps {
                    let row: Double = (Double(y) + down) * footprint
                    for along in taps {
                        let column: Double = (Double(x) + along) * footprint
                        total += scene(column, row)
                    }
                }
                let average: Double = total / 16
                return UInt8(max(0, min(255, average.rounded())))
            }
        }
    }

    private static func interlaced(_ pictures: [[UInt8]]) -> [VideoFrame] {
        stride(from: 0, to: pictures.count, by: 2).map { index in
            var woven = pictures[index]
            for row in stride(from: 1, to: recorded.height, by: 2) {
                let range = (row * recorded.width)..<((row + 1) * recorded.width)
                woven.replaceSubrange(range, with: pictures[index + 1][range])
            }
            return VideoFrame(
                luma: Plane(width: recorded.width, height: recorded.height, samples: woven),
                cb: Plane(width: recorded.width / 2, height: recorded.height / 2, fill: 128),
                cr: Plane(width: recorded.width / 2, height: recorded.height / 2, fill: 128),
                presentationTime: Rational(Int64(index / 2), 25), topFieldFirst: true)
        }
    }

    private static func render(
        _ scene: (Int, Double, Double) -> Double, remaster: Bool
    ) throws -> (output: [[UInt8]], truth: [[UInt8]]) {
        let truth = (0..<fields).map { field in picture(size) { scene(field, $0, $1) } }
        let source = (0..<fields).map { field in picture(recorded) { scene(field, $0, $1) } }
        var configuration = Rendering.configuration(source: recorded, output: size)
        configuration.remaster = remaster
        let rendered = try Rendering.run(interlaced(source), configuration)
        return (try Rendering.pictures(rendered).map(\.luma), truth)
    }

    private static func noise(_ column: Int, _ row: Int) -> Double {
        var value = UInt32(truncatingIfNeeded: column &* 374_761_393 &+ row &* 668_265_263)
        value = (value ^ (value >> 13)) &* 1_274_126_177
        return Double((value ^ (value >> 16)) & 255)
    }

    private static func texture(_ x: Double, _ y: Double) -> Double {
        let (across, down) = (x / 2.5, y / 2.5)
        let (column, row) = (Int(across.rounded(.down)), Int(down.rounded(.down)))
        let (right, below) = (across - Double(column), down - Double(row))
        let top = noise(column, row) * (1 - right) + noise(column + 1, row) * right
        let bottom = noise(column, row + 1) * (1 - right) + noise(column + 1, row + 1) * right
        return 50 + (top * (1 - below) + bottom * below) * 0.6
    }

    @Test func neighbouringFieldsRestoreDetailOneFieldCannotHold() throws {
        let scene = { (field: Int, x: Double, y: Double) in
            Self.texture(x + 0.35 * Double(field), y + 0.7 * Double(field))
        }
        let plain = try Self.render(scene, remaster: false)
        let recovered = try Self.render(scene, remaster: true)
        let before = Self.scored.map { Metrics.psnr(plain.output[$0], plain.truth[$0]) }.reduce(0, +)
        let after = Self.scored.map { Metrics.psnr(recovered.output[$0], recovered.truth[$0]) }.reduce(0, +)
        let count = Double(Self.scored.count)

        #expect(after / count >= before / count + 1, "plain \(before / count) recovered \(after / count)")
    }

    @Test(arguments: [false, true])
    func aStillStopsOnTheAskedFieldAndRepeatsIt(draft: Bool) throws {
        let pictures = (0..<Self.fields).map { field in
            Self.picture(Self.recorded) { Self.texture($0 + Double(field), $1) }
        }
        var configuration = Rendering.configuration(source: Self.recorded, output: Self.size)
        configuration.draft = draft
        configuration.remaster = true
        let engine = try VideoEngine(context: MetalContext(), configuration: configuration)
        let asked = Rational(8, 50)
        var rendered: [RenderedFrame] = []
        for frame in Self.interlaced(pictures) where rendered.last.map({ $0.presentationTime < asked }) ?? true {
            rendered += try engine.process(frame, framePeriod: Rational(1, 25), upTo: asked)
        }
        let again = try engine.renderLastAgain()

        #expect(rendered.last?.presentationTime == asked)
        #expect(again?.presentationTime == asked)
    }

    @Test func whatAppearsLaterNeverShowsInEarlierFields() throws {
        let change = 10
        let patch = (columns: 120..<232, rows: 90..<198)
        let still = { (_: Int, x: Double, y: Double) in Self.texture(x, y) }
        let changing = { (field: Int, x: Double, y: Double) in
            let replaced = field >= change && patch.columns.contains(Int(x)) && patch.rows.contains(Int(y))
            return replaced ? Self.texture(x + 517, y + 389) : Self.texture(x, y)
        }
        let indices = patch.rows.flatMap { row in patch.columns.map { row * Self.size.width + $0 } }
        let leaks = try [false, true].map { remaster in
            let undisturbed = try Self.render(still, remaster: remaster)
            let disturbed = try Self.render(changing, remaster: remaster)
            return (change - 3..<change).map { field in
                indices.filter { abs(Int(disturbed.output[field][$0]) - Int(undisturbed.output[field][$0])) > 8 }.count
            }
        }

        for (plain, recovered) in zip(leaks[0], leaks[1]) {
            #expect(recovered - plain < indices.count / 100, "deinterlacer \(leaks[0]), recovered \(leaks[1])")
        }
    }
}
