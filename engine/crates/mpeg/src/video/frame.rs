// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::{Plane, Rational, VideoFrame};

use super::headers::PictureHeader;
use super::motion::Source;

pub(crate) const LUMA: usize = 0;

#[derive(Debug, Default)]
pub(crate) struct PictureBuffer {
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) planes: [Vec<u8>; 3],
    pub(crate) top_field_first: bool,
    pub(crate) repeat_first_field: bool,
    pub(crate) is_progressive: bool,
    pub(crate) is_damaged: bool,
    pub(crate) pts: Option<i64>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct View {
    pub(crate) offset: usize,
    pub(crate) stride: usize,
    pub(crate) width: usize,
    pub(crate) height: usize,
}

impl PictureBuffer {
    pub(crate) fn reshape(&mut self, width: usize, height: usize) {
        if self.width == width && self.height == height {
            return;
        }
        self.width = width;
        self.height = height;
        for (index, plane) in self.planes.iter_mut().enumerate() {
            let size = if index == LUMA {
                width * height
            } else {
                width * height / 4
            };
            plane.clear();
            plane.resize(size, 128);
        }
    }

    pub(crate) fn describe(&mut self, header: &PictureHeader, pts: Option<i64>) {
        let is_field = header.structure.is_field();
        self.top_field_first = if is_field {
            header.structure.parity() == 0
        } else {
            header.top_field_first
        };
        self.repeat_first_field = header.repeat_first_field;
        self.is_progressive = !is_field && header.progressive_frame;
        self.is_damaged = false;
        self.pts = pts;
    }

    pub(crate) fn view(&self, plane: usize, field: Option<usize>) -> View {
        let shift = usize::from(plane != LUMA);
        let (width, height) = (self.width >> shift, self.height >> shift);
        match field {
            Some(parity) => View {
                offset: parity * width,
                stride: width * 2,
                width,
                height: height / 2,
            },
            None => View {
                offset: 0,
                stride: width,
                width,
                height,
            },
        }
    }

    pub(crate) fn source(&self, plane: usize, offset: usize, stride: usize) -> Source<'_> {
        Source {
            samples: self.planes[plane].get(offset..).unwrap_or_default(),
            stride,
        }
    }

    pub(crate) fn frame(&self, width: usize, height: usize) -> VideoFrame {
        let crop = |plane: usize, width: usize, height: usize| {
            let stride = self.view(plane, None).stride;
            let samples = if width == stride {
                self.planes[plane].get(..width * height).map(<[u8]>::to_vec)
            } else {
                let mut cropped = Vec::with_capacity(width * height);
                for row in self.planes[plane].chunks_exact(stride.max(1)).take(height) {
                    cropped.extend_from_slice(&row[..width.min(stride)]);
                }
                Some(cropped)
            };
            match samples {
                Some(samples) if samples.len() == width * height => Plane {
                    width,
                    height,
                    samples,
                },
                _ => Plane::filled(width, height, 128),
            }
        };
        VideoFrame {
            luma: crop(LUMA, width, height),
            cb: crop(1, width / 2, height / 2),
            cr: crop(2, width / 2, height / 2),
            presentation_time: Rational::ZERO,
            top_field_first: self.top_field_first,
            repeat_first_field: self.repeat_first_field,
            is_progressive: self.is_progressive,
            is_damaged: self.is_damaged,
        }
    }
}
