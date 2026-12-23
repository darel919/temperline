// SPDX-License-Identifier: AGPL-3.0-only

import CoreVideo
import Foundation
import TemperlineAnalysis
import TemperlineEngine
import TemperlineMPEG

enum DumpError: Error {
    case missingDirectory
    case unreadableBuffer
}

struct Case {
    var name: String
    var output = Raster(width: Sequence.width, height: Sequence.height)
    var scan = ScanType.topFirst
    var tenBit = false
    var detail = DetailLevel.off
    var draft = false
    var remaster = false
    var graded = false
    var stabilised = false
}

let hd = Raster(width: 1280, height: 720)

let cases = [
    Case(name: "deinterlace"),
    Case(name: "scaled", output: hd, detail: .natural),
    Case(name: "colour", graded: true),
    Case(name: "stabilised", stabilised: true),
    Case(name: "remaster", output: hd, detail: .natural, remaster: true),
    Case(name: "draft", draft: true),
    Case(name: "progressive", output: hd, scan: .progressive, detail: .crisp),
    Case(name: "tenbit", output: hd, scan: .bottomFirst, tenBit: true, detail: .natural),
]

func table() -> ColourTable {
    var result = ColourTable.identity
    for index in result.values.indices {
        let value = result.values[index]
        result.values[index] = SIMD3(
            value.x * value.x * 0.25 + value.x * 0.7 + 0.02,
            0.5 + (value.y - 0.5) * 1.15 + (value.x - 0.5) * 0.04,
            0.5 + (value.z - 0.5) * 0.9 - (value.y - 0.5) * 0.1)
    }
    return result
}

func append(_ frame: RenderedFrame, to data: inout Data) throws {
    try frame.wait()
    let buffer = frame.pixelBuffer
    CVPixelBufferLockBaseAddress(buffer, .readOnly)
    defer { CVPixelBufferUnlockBaseAddress(buffer, .readOnly) }
    let bytesPerSample = frame.isEightBit ? 1 : 2
    for plane in 0..<2 {
        guard let base = CVPixelBufferGetBaseAddressOfPlane(buffer, plane) else {
            throw DumpError.unreadableBuffer
        }
        let rowBytes = CVPixelBufferGetWidthOfPlane(buffer, plane) * (plane + 1) * bytesPerSample
        let stride = CVPixelBufferGetBytesPerRowOfPlane(buffer, plane)
        for row in 0..<CVPixelBufferGetHeightOfPlane(buffer, plane) {
            data.append(Data(bytes: base + row * stride, count: rowBytes))
        }
    }
}

func render(_ test: Case, frames: [VideoFrame], context: MetalContext) throws -> Data {
    let source = Raster(width: Sequence.width, height: Sequence.height)
    let configuration = EngineConfiguration(
        source: source, output: test.output, scan: test.scan, tenBit: test.tenBit, detail: test.detail,
        draft: test.draft, remaster: test.remaster)
    let engine = try VideoEngine(context: context, configuration: configuration)
    if test.graded {
        let graded = table()
        engine.setColour { _ in graded }
    }
    if test.stabilised {
        engine.setStabilisation { _ in FrameCorrection(x: 0.006, y: -0.004, angle: 0.008, zoom: 1.05) }
    }
    var data = Data()
    for frame in frames {
        for rendered in try engine.process(frame, framePeriod: Rational(1, 25)) {
            try append(rendered, to: &data)
        }
    }
    for rendered in try engine.finish() {
        try append(rendered, to: &data)
    }
    return data
}

guard CommandLine.arguments.count == 2 else { throw DumpError.missingDirectory }
let directory = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
let context = try MetalContext()
let frames = Sequence.frames()
for test in cases {
    let data = try render(test, frames: frames, context: context)
    try data.write(to: directory.appendingPathComponent("\(test.name).raw"))
    print("\(test.name) \(data.count)")
}
