// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::{Plane, VideoFrame};

pub fn plane_is_well_formed(plane: &Plane) -> bool {
    plane.samples.len() == plane.width * plane.height
}

pub fn is_well_formed(frame: &VideoFrame) -> bool {
    plane_is_well_formed(&frame.luma)
        && plane_is_well_formed(&frame.cb)
        && plane_is_well_formed(&frame.cr)
        && frame.cb.width > 0
        && frame.cb.height > 0
        && frame.cb.width == frame.cr.width
        && frame.cb.height == frame.cr.height
}

pub fn at_or_zero(plane: &Plane, x: usize, y: usize) -> u8 {
    plane.samples.get(y * plane.width + x).copied().unwrap_or(0)
}
