// SPDX-License-Identifier: AGPL-3.0-only

use super::motion_thumbnail::{MotionThumbnail, REDUCTION};
use super::rigid_motion::RigidMotion;
use super::vector::{Vec2, Vec3};

const ITERATIONS: usize = 8;
const BORDER: usize = 6;
const TOLERANCE: f32 = 24.0;
const CONVERGED: f32 = 0.01;
const SINGULAR: f32 = 1e-6;

struct Normal {
    columns: [Vec3; 3],
    gradient: Vec3,
}

impl Normal {
    fn step(&self) -> Option<Vec3> {
        let [a, b, c] = self.columns;
        let determinant = a.dot(b.cross(c));
        if !determinant.is_finite() || determinant.abs() <= SINGULAR {
            return None;
        }
        let solved = Vec3::new(
            b.cross(c).dot(self.gradient),
            c.cross(a).dot(self.gradient),
            a.cross(b).dot(self.gradient),
        ) / determinant;
        let step = -solved;
        step.is_finite().then_some(step)
    }
}

pub(super) fn refine(
    initial: RigidMotion,
    previous: &MotionThumbnail,
    current: &MotionThumbnail,
    source_size: Vec2,
    pixel_aspect: f32,
) -> RigidMotion {
    let mut motion = initial;
    for _ in 0..ITERATIONS {
        let alignment = Alignment {
            motion,
            previous,
            current,
            centre: source_size / 2.0,
            aspect: Vec2::new(pixel_aspect, 1.0),
        };
        let Some(step) = alignment.accumulate().step() else {
            break;
        };
        motion.shift += Vec2::new(step.x, step.y);
        motion.angle += step.z;
        if step.x.abs() + step.y.abs() < CONVERGED {
            break;
        }
    }
    motion
}

struct Alignment<'a> {
    motion: RigidMotion,
    previous: &'a MotionThumbnail,
    current: &'a MotionThumbnail,
    centre: Vec2,
    aspect: Vec2,
}

impl Alignment<'_> {
    fn accumulate(&self) -> Normal {
        let mut normal = Normal {
            columns: [Vec3::ZERO; 3],
            gradient: Vec3::ZERO,
        };
        for row in (BORDER..self.previous.height.saturating_sub(BORDER)).step_by(2) {
            for column in (BORDER..self.previous.width.saturating_sub(BORDER)).step_by(2) {
                self.add_pixel(&mut normal, row, column);
            }
        }
        normal
    }

    fn add_pixel(&self, normal: &mut Normal, row: usize, column: usize) {
        let scale = REDUCTION as f32;
        let source = Vec2::new(column as f32, row as f32) * scale + self.previous.origin;
        let position = (source - self.centre) * self.aspect;
        let moved = source + self.motion.motion_at(position) / self.aspect;
        let target = (moved - self.current.origin) / scale;
        let width = self.current.width;
        let height = self.current.height;
        if !(target.x >= 1.0
            && target.y >= 1.0
            && target.x < width as f32 - 2.0
            && target.y < height as f32 - 2.0)
        {
            return;
        }
        let x = target.x as usize;
        let y = target.y as usize;
        let fraction = target - Vec2::new(x as f32, y as f32);
        let index = y * width + x;
        let samples = &self.current.samples;
        let sample =
            |offset: isize| bilinear(samples, (index as isize + offset) as usize, width, fraction);
        let error =
            sample(0) - f32::from(self.previous.samples[row * self.previous.width + column]);
        let distance = error / TOLERANCE;
        if distance.is_nan() || distance.abs() >= 1.0 {
            return;
        }
        let weight = (1.0 - distance * distance) * (1.0 - distance * distance);
        let slope = Vec2::new(
            sample(1) - sample(-1),
            sample(width as isize) - sample(-(width as isize)),
        ) / (2.0 * scale)
            / self.aspect;
        let jacobian = Vec3::new(
            slope.x,
            slope.y,
            slope.y * position.x - slope.x * position.y,
        );
        let weighted = jacobian * weight;
        normal.columns[0] += weighted * jacobian.x;
        normal.columns[1] += weighted * jacobian.y;
        normal.columns[2] += weighted * jacobian.z;
        normal.gradient += weighted * error;
    }
}

fn bilinear(samples: &[u8], index: usize, width: usize, fraction: Vec2) -> f32 {
    let top =
        f32::from(samples[index]) * (1.0 - fraction.x) + f32::from(samples[index + 1]) * fraction.x;
    let bottom = f32::from(samples[index + width]) * (1.0 - fraction.x)
        + f32::from(samples[index + width + 1]) * fraction.x;
    top * (1.0 - fraction.y) + bottom * fraction.y
}
