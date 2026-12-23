// SPDX-License-Identifier: AGPL-3.0-only

import CoreVideo
import Metal
import Testing
import TemperlineAnalysis
import TemperlineEngine
import TemperlineMPEG

private let prdSizes: [(Raster, DisplayShape, SizeSetting, Raster)] = [
    (Raster(width: 720, height: 576), .fourByThree, .original, Raster(width: 768, height: 576)),
    (Raster(width: 720, height: 576), .fourByThree, .hd720, Raster(width: 960, height: 720)),
    (Raster(width: 720, height: 576), .fourByThree, .hd1080, Raster(width: 1440, height: 1080)),
    (Raster(width: 720, height: 576), .sixteenByNine, .original, Raster(width: 1024, height: 576)),
    (Raster(width: 720, height: 576), .sixteenByNine, .hd720, Raster(width: 1280, height: 720)),
    (Raster(width: 720, height: 576), .sixteenByNine, .hd1080, Raster(width: 1920, height: 1080)),
    (Raster(width: 720, height: 480), .fourByThree, .original, Raster(width: 720, height: 540)),
    (Raster(width: 720, height: 480), .fourByThree, .hd720, Raster(width: 960, height: 720)),
    (Raster(width: 720, height: 480), .fourByThree, .hd1080, Raster(width: 1440, height: 1080)),
    (Raster(width: 720, height: 480), .sixteenByNine, .original, Raster(width: 960, height: 540)),
    (Raster(width: 720, height: 480), .sixteenByNine, .hd720, Raster(width: 1280, height: 720)),
    (Raster(width: 720, height: 480), .sixteenByNine, .hd1080, Raster(width: 1920, height: 1080)),
]

@Suite(.enabled(if: MTLCreateSystemDefaultDevice() != nil))
struct VideoEngineTests {
    @Test(arguments: [ScanType.topFirst, .bottomFirst])
    func interlacedInputYieldsTwoFramesPerInputFrame(scan: ScanType) throws {
        let input = Footage.frames(Footage.pal, count: 10, panning: 3)
        let rendered = try Rendering.run(input, Rendering.configuration(scan: scan))
        #expect(rendered.count == 2 * input.count)
        #expect(rendered.map(\.presentationTime) == (0..<rendered.count).map { Rational(Int64($0), 50) })
    }

    @Test func aResetEngineShowsNothingFromBeforeTheJump() throws {
        let engine = try VideoEngine(context: MetalContext(), configuration: Rendering.configuration(scan: .topFirst))
        let input = Footage.frames(Footage.pal, count: 10, panning: 3)
        for frame in input.suffix(5) {
            _ = try engine.process(frame, framePeriod: Footage.framePeriod)
        }
        engine.reset()
        var rendered: [RenderedFrame] = []
        for frame in input.prefix(5) {
            rendered += try engine.process(frame, framePeriod: Footage.framePeriod)
        }
        rendered += try engine.finish()
        #expect(rendered.map(\.presentationTime) == (0..<10).map { Rational(Int64($0), 50) })
    }

    @Test func aDraftShowsBothFieldsWithoutWaitingForLaterFrames() throws {
        var configuration = Rendering.configuration(scan: .topFirst)
        configuration.draft = true
        let engine = try VideoEngine(context: MetalContext(), configuration: configuration)
        let first = try #require(Footage.frames(Footage.pal, count: 1, panning: 3).first)
        let rendered = try engine.process(first, framePeriod: Footage.framePeriod)
        #expect(rendered.map(\.presentationTime) == [Rational(0, 50), Rational(1, 50)])
        #expect(try engine.finish().isEmpty)
    }

    @Test func progressiveInputPassesOneForOne() throws {
        let input = Footage.frames(Footage.pal, count: 10, panning: 3)
        let rendered = try Rendering.run(input, Rendering.configuration(scan: .progressive))
        #expect(rendered.count == input.count)
        #expect(rendered.map(\.presentationTime) == input.map(\.presentationTime))
    }

    @Test func identicalInputRendersIdenticalBytes() throws {
        let input = Footage.frames(Footage.pal, count: 8, panning: 3)
        let configuration = Rendering.configuration(scan: .bottomFirst)
        let first = try Rendering.pictures(try Rendering.run(input, configuration))
        let second = try Rendering.pictures(try Rendering.run(input, configuration))
        #expect(first == second)
    }

    @Test(arguments: prdSizes)
    func rendersEveryPrdSize(source: Raster, shape: DisplayShape, setting: SizeSetting, expected: Raster) throws {
        let size = OutputSizing.size(raster: source, shape: shape, setting: setting)
        #expect(size == expected)
        let rendered = try Rendering.run(
            Footage.frames(source, count: 2, panning: 3), Rendering.configuration(source: source, output: size))
        #expect(rendered.count == 4)
        for frame in rendered {
            #expect(CVPixelBufferGetWidth(frame.pixelBuffer) == expected.width)
            #expect(CVPixelBufferGetHeight(frame.pixelBuffer) == expected.height)
        }
    }

    @Test(arguments: [(true, kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange), (false, kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange)])
    func outputUsesRequestedBitDepth(tenBit: Bool, format: OSType) throws {
        let rendered = try Rendering.run(
            Footage.frames(Footage.pal, count: 2, panning: 3), Rendering.configuration(tenBit: tenBit))
        #expect(!rendered.isEmpty)
        for frame in rendered {
            #expect(CVPixelBufferGetPixelFormatType(frame.pixelBuffer) == format)
            #expect(frame.isEightBit == !tenBit)
        }
    }
}
