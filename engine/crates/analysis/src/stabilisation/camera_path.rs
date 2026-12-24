// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::Plane;

use super::measure::measure_batch;
use super::motion_thumbnail::MotionThumbnail;
use super::rigid_motion::RigidMotion;
use super::vector::{Vec2, Vec3};

#[derive(Debug, Clone)]
pub struct MeasuredField {
    pub luma: Plane,
    pub parity: Option<usize>,
    pub time: f64,
}

#[derive(Debug, Clone)]
pub struct CameraPath {
    times: Vec<f64>,
    x: Vec<f32>,
    y: Vec<f32>,
    angle: Vec<f32>,
    support: Vec<f32>,
    unmeasured: Vec<bool>,
    recent: Vec<MotionThumbnail>,
    pixel_aspect: f32,
}

impl PartialEq for CameraPath {
    fn eq(&self, other: &Self) -> bool {
        self.times == other.times
            && self.x == other.x
            && self.y == other.y
            && self.angle == other.angle
            && self.support == other.support
    }
}

impl CameraPath {
    pub fn new(pixel_aspect: f32) -> Self {
        Self {
            times: Vec::new(),
            x: Vec::new(),
            y: Vec::new(),
            angle: Vec::new(),
            support: Vec::new(),
            unmeasured: Vec::new(),
            recent: Vec::new(),
            pixel_aspect,
        }
    }

    pub fn restored(pixel_aspect: f32, samples: &[(f64, [f32; 4])]) -> Self {
        let mut path = Self::new(pixel_aspect);
        for &(time, [x, y, angle, support]) in samples {
            path.times.push(time);
            path.x.push(x);
            path.y.push(y);
            path.angle.push(angle);
            path.support.push(support);
            path.unmeasured.push(false);
        }
        path
    }

    pub fn times(&self) -> &[f64] {
        &self.times
    }

    pub fn x(&self) -> &[f32] {
        &self.x
    }

    pub fn y(&self) -> &[f32] {
        &self.y
    }

    pub fn angle(&self) -> &[f32] {
        &self.angle
    }

    pub fn support(&self) -> &[f32] {
        &self.support
    }

    pub fn add(&mut self, fields: &[MeasuredField]) {
        let thumbnails = fields
            .iter()
            .map(|field| MotionThumbnail::new(&field.luma, field.parity))
            .collect();
        let times: Vec<f64> = fields.iter().map(|field| field.time).collect();
        self.add_thumbnails(thumbnails, &times);
    }

    pub(super) fn add_thumbnails(&mut self, fresh: Vec<MotionThumbnail>, times: &[f64]) {
        let Some(size) = fresh.first().map(|thumbnail| thumbnail.source) else {
            return;
        };
        let carried = self.recent.len();
        let mut images = std::mem::take(&mut self.recent);
        images.extend(fresh);
        let steps = measure_batch(&images, carried, size, self.pixel_aspect);
        for (motions, time) in steps.iter().zip(times) {
            self.append(motions, size, *time);
        }
        let keep = images.len().saturating_sub(2);
        self.recent = images.split_off(keep);
    }

    pub fn append(&mut self, motions: &[Option<RigidMotion>], size: Vec2, time: f64) {
        let extent = size * Vec2::new(self.pixel_aspect, 1.0);
        let measured: Vec<(usize, Vec3)> = motions
            .iter()
            .enumerate()
            .filter_map(|(age, motion)| {
                let motion = motion.as_ref()?;
                let index = self.times.len().checked_sub(age + 1)?;
                let step = Vec3::new(
                    motion.shift.x / extent.x,
                    motion.shift.y / extent.y,
                    motion.angle,
                );
                Some((index, self.position(index) + step))
            })
            .collect();
        let trusted: Vec<(usize, Vec3)> = measured
            .iter()
            .filter(|(index, _)| !self.is_unmeasured(*index))
            .copied()
            .collect();
        let used: &[(usize, Vec3)] = if trusted.is_empty() {
            &measured[..measured.len().min(1)]
        } else {
            &trusted
        };
        let position = if used.is_empty() {
            self.continued_position()
        } else {
            used.iter()
                .fold(Vec3::ZERO, |sum, (_, sample)| sum + *sample)
                / used.len() as f32
        };
        let measurable = motions
            .iter()
            .flatten()
            .map(|motion| motion.support)
            .reduce(f32::max);
        let fallback = if self.times.is_empty() { 1.0 } else { 0.0 };
        self.support.push(measurable.unwrap_or(fallback));
        self.unmeasured.push(used.is_empty());
        self.times.push(time);
        self.x.push(position.x);
        self.y.push(position.y);
        self.angle.push(position.z);
        if !trusted.is_empty() {
            self.bridge_gap();
        }
    }

    fn position(&self, index: usize) -> Vec3 {
        Vec3::new(self.x[index], self.y[index], self.angle[index])
    }

    fn is_unmeasured(&self, index: usize) -> bool {
        self.unmeasured.get(index).copied().unwrap_or(false)
    }

    fn continued_position(&self) -> Vec3 {
        let count = self.times.len();
        if count == 0 {
            return Vec3::ZERO;
        }
        let last = self.position(count - 1);
        let first = self.position(count.saturating_sub(2));
        2.0 * last - first
    }

    fn bridge_gap(&mut self) {
        let end = self.times.len().saturating_sub(1);
        let mut start = end.saturating_sub(1);
        while start > 0 && self.unmeasured[start] {
            start -= 1;
        }
        if end - start <= 1 {
            return;
        }
        for values in [&mut self.x, &mut self.y, &mut self.angle] {
            interpolate(values, start, end);
        }
    }
}

fn interpolate(values: &mut [f32], start: usize, end: usize) {
    let (from, to) = (values[start], values[end]);
    let span = (end - start) as f32;
    for (offset, value) in values[start + 1..end].iter_mut().enumerate() {
        let share = (offset + 1) as f32 / span;
        *value = from + (to - from) * share;
    }
}
