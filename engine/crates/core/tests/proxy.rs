// SPDX-License-Identifier: AGPL-3.0-only

use temperline_core::side_by_side;
use temperline_model::{OutputFrame, Raster, Rational};

fn flat(width: usize, height: usize, luma: u8, cb: u8, cr: u8) -> OutputFrame {
    OutputFrame {
        size: Raster::new(width, height),
        ten_bit: false,
        luma: vec![luma; width * height],
        chroma: [cb, cr].repeat(width * height / 4),
        time: Rational::ZERO,
    }
}

#[test]
fn puts_the_halved_before_left_of_the_halved_after() {
    let before = flat(8, 8, 20, 40, 60);
    let after = flat(8, 8, 200, 180, 160);
    let picture = side_by_side(&before, &after);
    let picture = picture.map(|picture| (picture.size, picture.nv12));
    let luma = [20, 20, 20, 20, 200, 200, 200, 200].repeat(4);
    let chroma = [40, 60, 40, 60, 180, 160, 180, 160].repeat(2);
    assert_eq!(picture, Some((Raster::new(8, 4), [luma, chroma].concat())));
}

#[test]
fn refuses_pictures_that_do_not_match_their_size() {
    let good = flat(8, 8, 1, 2, 3);
    let mut short = good.clone();
    short.luma.pop();
    assert_eq!(side_by_side(&good, &short), None);
    assert_eq!(side_by_side(&good, &flat(16, 8, 1, 2, 3)), None);
}
