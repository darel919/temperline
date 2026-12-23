// SPDX-License-Identifier: AGPL-3.0-only

import Metal
import Testing
import TemperlineEngine
import TemperlineMPEG

@Suite(.enabled(if: MTLCreateSystemDefaultDevice() != nil))
struct ColourCleanupTests {
    private static let width = 720
    private static let height = 576

    private static func frame(cb: (Int, Int) -> Int, cr: (Int, Int) -> Int) -> VideoFrame {
        func plane(_ width: Int, _ height: Int, _ sample: (Int, Int) -> Int) -> Plane {
            let samples = (0..<height).flatMap { y in (0..<width).map { x in UInt8(sample(x, y)) } }
            return Plane(width: width, height: height, samples: samples)
        }
        return VideoFrame(
            luma: plane(width, height) { _, _ in 120 }, cb: plane(width / 2, height / 2, cb),
            cr: plane(width / 2, height / 2, cr), presentationTime: Rational(0, 25), topFieldFirst: true)
    }

    private static func sequence(cb: (Int, Int, Int) -> Int, cr: (Int, Int, Int) -> Int) -> [VideoFrame] {
        (0..<12).map { index in
            var result = frame(cb: { cb($0, $1, index) }, cr: { cr($0, $1, index) })
            result.luma.samples = (0..<height).flatMap { y in
                (0..<width).map { (x: Int) -> UInt8 in
                    let square: Int = (x / 8 + y / 8) % 2
                    return UInt8(100 + square * 40)
                }
            }
            result.presentationTime = Rational(Int64(index), 25)
            return result
        }
    }

    private static func fullQuality(_ frames: [VideoFrame], clean: Bool) throws -> [OutputPicture] {
        var configuration = Rendering.configuration()
        configuration.remaster = clean
        return try Rendering.pictures(Rendering.run(frames, configuration))
    }

    private static func drifting(_ x: Int, _ y: Int, _ index: Int) -> Int {
        ((x / 24) * 5 + (y / 24) * 3 + index * 7) % 5 * 3 - 6
    }

    private static func flatPositions(_ plane: [UInt8]) -> [Int] {
        let columns = width / 2
        let neighbourhood = (-2...2).flatMap { row in (-2...2).map { column in row * columns + column } }
        return (2 * columns + 2..<plane.count - 2 * columns - 2).filter { index in
            neighbourhood.allSatisfy { abs(Int(plane[index + $0]) - Int(plane[index])) <= 2 }
        }
    }

    private static func render(_ frame: VideoFrame, scan: ScanType, clean: Bool) throws -> [OutputPicture] {
        var configuration = Rendering.configuration(scan: scan)
        configuration.draft = true
        configuration.remaster = clean
        return try Rendering.pictures(Rendering.run([frame], configuration))
    }

    private static func speckle(_ x: Int, _ y: Int) -> Int {
        (x * 7 + y * 13) % 5 * 5 - 10
    }

    private static func spread(_ samples: [UInt8]) -> Double {
        let mean = Metrics.mean(samples)
        let squares: Double = samples.reduce(0) { (sum: Double, sample: UInt8) -> Double in
            let offset: Double = Double(sample) - mean
            return sum + offset * offset
        }
        return (squares / Double(samples.count)).squareRoot()
    }

    @Test(arguments: [ScanType.progressive, .topFirst])
    func colourSpeckleIsCalmedWhileBrightnessIsUntouched(scan: ScanType) throws {
        let noisy = Self.frame(cb: { 128 + Self.speckle($0, $1) }, cr: { 128 + Self.speckle($1, $0) })
        let plain = try #require(try Self.render(noisy, scan: scan, clean: false).first)
        let cleaned = try #require(try Self.render(noisy, scan: scan, clean: true).first)

        #expect(Self.spread(cleaned.cb) < Self.spread(plain.cb) * 0.5)
        #expect(Self.spread(cleaned.cr) < Self.spread(plain.cr) * 0.5)
        #expect(cleaned.luma == plain.luma)
    }

    @Test func aStrongColourEdgeStaysSharp() throws {
        let edge = Self.frame(cb: { x, _ in x < 180 ? 90 : 170 }, cr: { _, _ in 128 })
        let plain = try Self.render(edge, scan: .progressive, clean: false)
        let cleaned = try Self.render(edge, scan: .progressive, clean: true)

        #expect(cleaned == plain)
    }

    @Test func theTwoFieldsNeverShareColour() throws {
        let fields = Self.frame(cb: { _, y in y.isMultiple(of: 2) ? 134 : 122 }, cr: { _, _ in 128 })
        let plain = try Self.render(fields, scan: .topFirst, clean: false)
        let cleaned = try Self.render(fields, scan: .topFirst, clean: true)

        #expect(cleaned == plain)
    }

    @Test func colourThatFlickersFromFrameToFrameIsSteadied() throws {
        let frames = Self.sequence(
            cb: { 128 + Self.drifting($0, $1, $2) }, cr: { 128 + Self.drifting($1, $0, $2) })
        let plain = try Self.fullQuality(frames, clean: false)
        let cleaned = try Self.fullQuality(frames, clean: true)

        #expect(Self.spread(cleaned[12].cb) < Self.spread(plain[12].cb) * 0.7)
        #expect(Self.spread(cleaned[12].cr) < Self.spread(plain[12].cr) * 0.7)
    }

    @Test func aMovingColourLeavesNoTrail() throws {
        let frames = Self.sequence(
            cb: { x, y, index in (index * 12..<index * 12 + 40).contains(x) && (100..<180).contains(y) ? 190 : 128 },
            cr: { _, _, _ in 128 })
        let plain = try Self.fullQuality(frames, clean: false)
        let cleaned = try Self.fullQuality(frames, clean: true)

        for (before, after) in zip(plain, cleaned) {
            let flat = Self.flatPositions(before.cb)
            #expect(flat.count > before.cb.count * 9 / 10)
            #expect(flat.allSatisfy { abs(Int(before.cb[$0]) - Int(after.cb[$0])) <= 3 })
        }
    }
}
