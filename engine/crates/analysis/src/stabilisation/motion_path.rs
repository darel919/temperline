// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::{DisplayShape, Raster, Rational, ScanType, VideoFrame};

use super::camera_path::CameraPath;
use super::motion_thumbnail::MotionThumbnail;
use super::plan::StabilisationPlan;
use crate::sizing::{SizeSetting, output_size};

const BATCH: usize = 32;

#[derive(Debug, Clone, PartialEq)]
pub struct MotionAnalysis {
    pub path: CameraPath,
    pub display_aspect: f32,
}

impl MotionAnalysis {
    pub fn plan(&self, strength: f64) -> StabilisationPlan {
        StabilisationPlan::new(&self.path, strength, self.display_aspect)
    }
}

pub struct MotionPathBuilder {
    path: CameraPath,
    display_aspect: f32,
    scan: ScanType,
    frame_period: f64,
    thumbnails: Vec<MotionThumbnail>,
    times: Vec<f64>,
}

impl MotionPathBuilder {
    pub fn new(raster: Raster, shape: DisplayShape, frame_rate: Rational, scan: ScanType) -> Self {
        let square = output_size(raster, shape, SizeSetting::Original);
        let display_aspect = square.width as f32 / square.height as f32;
        let pixel_aspect = display_aspect * raster.height as f32 / raster.width as f32;
        Self {
            path: CameraPath::new(pixel_aspect),
            display_aspect,
            scan,
            frame_period: frame_rate.denominator() as f64 / frame_rate.numerator() as f64,
            thumbnails: Vec::new(),
            times: Vec::new(),
        }
    }

    pub fn push(&mut self, frame: &VideoFrame) {
        let time = frame.presentation_time.seconds();
        if self.scan == ScanType::Progressive {
            self.push_field(frame, None, time);
        } else {
            let first = if self.scan == ScanType::TopFirst {
                0
            } else {
                1
            };
            self.push_field(frame, Some(first), time);
            self.push_field(frame, Some(1 - first), time + self.frame_period / 2.0);
        }
        if self.times.len() >= BATCH {
            self.flush();
        }
    }

    pub fn finish(mut self) -> MotionAnalysis {
        self.flush();
        MotionAnalysis {
            path: self.path,
            display_aspect: self.display_aspect,
        }
    }

    fn push_field(&mut self, frame: &VideoFrame, parity: Option<usize>, time: f64) {
        self.thumbnails
            .push(MotionThumbnail::new(&frame.luma, parity));
        self.times.push(time);
    }

    fn flush(&mut self) {
        let thumbnails = std::mem::take(&mut self.thumbnails);
        let times = std::mem::take(&mut self.times);
        self.path.add_thumbnails(thumbnails, &times);
    }
}
