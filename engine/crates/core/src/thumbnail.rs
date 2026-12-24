// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::{DisplayShape, FrameSource, Plane, Rational, VideoFrame};

use crate::sequence::VideoSequence;
use crate::{CoreError, Recording};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thumbnail {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

pub fn thumbnail(recording: &Recording, maximum_width: usize) -> Result<Thumbnail, CoreError> {
    let frame = VideoSequence::seeking(recording, Rational::ZERO)?
        .next_frame()?
        .ok_or(CoreError::NoFrames)?;
    scaled(&frame, recording.info().shape, maximum_width).ok_or(CoreError::NoFrames)
}

fn scaled(frame: &VideoFrame, shape: DisplayShape, maximum_width: usize) -> Option<Thumbnail> {
    let luma = &frame.luma;
    if luma.width == 0 || luma.height == 0 || frame.cb.samples.is_empty() {
        return None;
    }
    let width = maximum_width.clamp(1, luma.width);
    let height = match shape {
        DisplayShape::FourByThree => width * 3 / 4,
        DisplayShape::SixteenByNine => width * 9 / 16,
    }
    .max(1);
    let mut rgba = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        let source_y = (y * luma.height / height).min(luma.height - 1);
        for x in 0..width {
            let source_x = (x * luma.width / width).min(luma.width - 1);
            rgba.extend(pixel(frame, source_x, source_y));
        }
    }
    Some(Thumbnail {
        width,
        height,
        rgba,
    })
}

fn pixel(frame: &VideoFrame, x: usize, y: usize) -> [u8; 4] {
    let chroma = |plane: &Plane| {
        let column = (x / 2).min(plane.width - 1);
        let row = (y / 2).min(plane.height - 1);
        f64::from(plane.samples[row * plane.width + column]) - 128.0
    };
    let (cb, cr) = (chroma(&frame.cb), chroma(&frame.cr));
    let bright = (f64::from(frame.luma.samples[y * frame.luma.width + x]) - 16.0).max(0.0) * 1.164;
    let clamp = |value: f64| value.round().clamp(0.0, 255.0) as u8;
    [
        clamp(bright + 1.596 * cr),
        clamp(bright - 0.392 * cb - 0.813 * cr),
        clamp(bright + 2.017 * cb),
        255,
    ]
}
