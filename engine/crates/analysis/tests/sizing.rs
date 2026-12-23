// SPDX-License-Identifier: AGPL-3.0-only

use temperline_analysis::{SizeSetting, output_size};
use temperline_model::{DisplayShape, Raster};

const SETTINGS: [SizeSetting; 3] = [
    SizeSetting::Original,
    SizeSetting::Hd720,
    SizeSetting::Hd1080,
];
const SHAPES: [DisplayShape; 2] = [DisplayShape::FourByThree, DisplayShape::SixteenByNine];

fn size(width: usize, height: usize, shape: DisplayShape, setting: SizeSetting) -> Raster {
    output_size(Raster::new(width, height), shape, setting)
}

#[test]
fn original_size_stretches_only_horizontally() {
    assert_eq!(
        size(720, 576, DisplayShape::FourByThree, SizeSetting::Original),
        Raster::new(768, 576)
    );
    assert_eq!(
        size(720, 576, DisplayShape::SixteenByNine, SizeSetting::Original),
        Raster::new(1024, 576)
    );
    assert_eq!(
        size(720, 480, DisplayShape::FourByThree, SizeSetting::Original),
        Raster::new(720, 540)
    );
    assert_eq!(
        size(720, 480, DisplayShape::SixteenByNine, SizeSetting::Original),
        Raster::new(960, 540)
    );
}

#[test]
fn pal_table_rows() {
    for width in [720, 704, 352] {
        assert_eq!(
            size(width, 576, DisplayShape::FourByThree, SizeSetting::Hd720),
            Raster::new(960, 720)
        );
        assert_eq!(
            size(width, 576, DisplayShape::FourByThree, SizeSetting::Hd1080),
            Raster::new(1440, 1080)
        );
        assert_eq!(
            size(width, 576, DisplayShape::SixteenByNine, SizeSetting::Hd720),
            Raster::new(1280, 720)
        );
        assert_eq!(
            size(width, 576, DisplayShape::SixteenByNine, SizeSetting::Hd1080),
            Raster::new(1920, 1080)
        );
        assert_eq!(
            size(width, 576, DisplayShape::FourByThree, SizeSetting::Original),
            Raster::new(768, 576)
        );
        assert_eq!(
            size(
                width,
                576,
                DisplayShape::SixteenByNine,
                SizeSetting::Original
            ),
            Raster::new(1024, 576)
        );
    }
}

#[test]
fn ntsc_table_rows() {
    for width in [720, 704, 352] {
        assert_eq!(
            size(width, 480, DisplayShape::FourByThree, SizeSetting::Hd720),
            Raster::new(960, 720)
        );
        assert_eq!(
            size(width, 480, DisplayShape::FourByThree, SizeSetting::Hd1080),
            Raster::new(1440, 1080)
        );
        assert_eq!(
            size(width, 480, DisplayShape::SixteenByNine, SizeSetting::Hd720),
            Raster::new(1280, 720)
        );
        assert_eq!(
            size(width, 480, DisplayShape::SixteenByNine, SizeSetting::Hd1080),
            Raster::new(1920, 1080)
        );
        assert_eq!(
            size(width, 480, DisplayShape::FourByThree, SizeSetting::Original),
            Raster::new(720, 540)
        );
        assert_eq!(
            size(
                width,
                480,
                DisplayShape::SixteenByNine,
                SizeSetting::Original
            ),
            Raster::new(960, 540)
        );
    }
}

#[test]
fn all_settings_and_shapes_are_covered() {
    for setting in SETTINGS {
        for shape in SHAPES {
            let result = size(720, 576, shape, setting);
            assert!(result.width > 0);
            assert!(result.height > 0);
        }
    }
}
