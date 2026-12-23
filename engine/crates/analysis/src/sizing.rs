// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::{DisplayShape, Raster};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SizeSetting {
    Original,
    Hd720,
    Hd1080,
}

pub fn output_size(raster: Raster, shape: DisplayShape, setting: SizeSetting) -> Raster {
    let four_by_three = shape == DisplayShape::FourByThree;
    match setting {
        SizeSetting::Original => original_size(raster.is_pal(), shape),
        SizeSetting::Hd720 => Raster::new(if four_by_three { 960 } else { 1280 }, 720),
        SizeSetting::Hd1080 => Raster::new(if four_by_three { 1440 } else { 1920 }, 1080),
    }
}

fn original_size(is_pal: bool, shape: DisplayShape) -> Raster {
    match (is_pal, shape) {
        (true, DisplayShape::FourByThree) => Raster::new(768, 576),
        (true, DisplayShape::SixteenByNine) => Raster::new(1024, 576),
        (false, DisplayShape::FourByThree) => Raster::new(720, 540),
        (false, DisplayShape::SixteenByNine) => Raster::new(960, 540),
    }
}
