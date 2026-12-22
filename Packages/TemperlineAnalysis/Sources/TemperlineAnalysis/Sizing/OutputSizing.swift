// SPDX-License-Identifier: AGPL-3.0-only

import TemperlineMPEG

public enum OutputSizing {
    public static func size(raster: Raster, shape: DisplayShape, setting: SizeSetting) -> Raster {
        switch setting {
        case .original:
            return originalSize(isPAL: raster.isPAL, shape: shape)
        case .hd720:
            return Raster(width: shape == .fourByThree ? 960 : 1280, height: 720)
        case .hd1080:
            return Raster(width: shape == .fourByThree ? 1440 : 1920, height: 1080)
        }
    }

    private static func originalSize(isPAL: Bool, shape: DisplayShape) -> Raster {
        switch (isPAL, shape) {
        case (true, .fourByThree):
            return Raster(width: 768, height: 576)
        case (true, .sixteenByNine):
            return Raster(width: 1024, height: 576)
        case (false, .fourByThree):
            return Raster(width: 720, height: 540)
        case (false, .sixteenByNine):
            return Raster(width: 960, height: 540)
        }
    }
}
