// SPDX-License-Identifier: AGPL-3.0-only

use crate::{MediaError, Rational};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub width: usize,
    pub height: usize,
    pub samples: Vec<u8>,
}

impl Plane {
    pub fn filled(width: usize, height: usize, value: u8) -> Self {
        Self {
            width,
            height,
            samples: vec![value; width * height],
        }
    }

    pub fn row(&self, y: usize) -> &[u8] {
        &self.samples[y * self.width..(y + 1) * self.width]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFrame {
    pub luma: Plane,
    pub cb: Plane,
    pub cr: Plane,
    pub presentation_time: Rational,
    pub top_field_first: bool,
    pub repeat_first_field: bool,
    pub is_progressive: bool,
    pub is_damaged: bool,
}

pub trait FrameSource {
    fn next_frame(&mut self) -> Result<Option<VideoFrame>, MediaError>;
}
