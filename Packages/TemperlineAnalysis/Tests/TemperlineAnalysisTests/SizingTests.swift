// SPDX-License-Identifier: AGPL-3.0-only

import TemperlineMPEG
import Testing

@testable import TemperlineAnalysis

struct SizingTests {
    @Test func originalSizeStretchesOnlyHorizontally() {
        #expect(size(720, 576, .fourByThree, .original) == Raster(width: 768, height: 576))
        #expect(size(720, 576, .sixteenByNine, .original) == Raster(width: 1024, height: 576))
        #expect(size(720, 480, .fourByThree, .original) == Raster(width: 720, height: 540))
        #expect(size(720, 480, .sixteenByNine, .original) == Raster(width: 960, height: 540))
    }

    @Test func palTableRows() {
        for width in [720, 704, 352] {
            #expect(size(width, 576, .fourByThree, .hd720) == Raster(width: 960, height: 720))
            #expect(size(width, 576, .fourByThree, .hd1080) == Raster(width: 1440, height: 1080))
            #expect(size(width, 576, .sixteenByNine, .hd720) == Raster(width: 1280, height: 720))
            #expect(size(width, 576, .sixteenByNine, .hd1080) == Raster(width: 1920, height: 1080))
            #expect(size(width, 576, .fourByThree, .original) == Raster(width: 768, height: 576))
            #expect(size(width, 576, .sixteenByNine, .original) == Raster(width: 1024, height: 576))
        }
    }

    @Test func ntscTableRows() {
        for width in [720, 704, 352] {
            #expect(size(width, 480, .fourByThree, .hd720) == Raster(width: 960, height: 720))
            #expect(size(width, 480, .fourByThree, .hd1080) == Raster(width: 1440, height: 1080))
            #expect(size(width, 480, .sixteenByNine, .hd720) == Raster(width: 1280, height: 720))
            #expect(size(width, 480, .sixteenByNine, .hd1080) == Raster(width: 1920, height: 1080))
            #expect(size(width, 480, .fourByThree, .original) == Raster(width: 720, height: 540))
            #expect(size(width, 480, .sixteenByNine, .original) == Raster(width: 960, height: 540))
        }
    }

    @Test func allSettingsAndShapesAreCovered() {
        for setting in SizeSetting.allCases {
            for shape in DisplayShape.allCases {
                let result = size(720, 576, shape, setting)
                #expect(result.width > 0)
                #expect(result.height > 0)
            }
        }
    }

    private func size(_ width: Int, _ height: Int, _ shape: DisplayShape, _ setting: SizeSetting) -> Raster {
        OutputSizing.size(raster: Raster(width: width, height: height), shape: shape, setting: setting)
    }
}
