// SPDX-License-Identifier: AGPL-3.0-only

import Metal
import Testing
import TemperlineEngine
import TemperlineMPEG

@Suite(.enabled(if: MTLCreateSystemDefaultDevice() != nil))
struct StillChartTests {
    @Test func fineVerticalDetailSurvivesDeinterlacing() throws {
        let chart = Footage.frames(Footage.pal, count: 4, panning: 0)
        let pictures = try Rendering.pictures(try Rendering.run(chart, Rendering.configuration()))
        let reference = Array(repeating: chart[0].luma.samples, count: pictures.count).flatMap { $0 }
        let measured = pictures.flatMap(\.luma)
        #expect(measured.count == reference.count)
        let psnr = Metrics.psnr(measured, reference)
        #expect(psnr >= 45, "measured luma PSNR \(psnr) dB")
    }

    @Test func untouchedColourKeepsMeanLevels() throws {
        let chart = Footage.frames(Footage.pal, count: 4, panning: 0)
        let source = chart[0]
        let pictures = try Rendering.pictures(try Rendering.run(chart, Rendering.configuration()))
        let luma = pictures.flatMap(\.luma)
        let cb = pictures.flatMap(\.cb)
        let cr = pictures.flatMap(\.cr)
        #expect(abs(Metrics.mean(luma) - Metrics.mean(source.luma.samples)) < 0.5)
        #expect(abs(Metrics.mean(cb) - Metrics.mean(source.cb.samples)) < 0.5)
        #expect(abs(Metrics.mean(cr) - Metrics.mean(source.cr.samples)) < 0.5)
    }
}
