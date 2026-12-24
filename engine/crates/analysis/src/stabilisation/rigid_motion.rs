// SPDX-License-Identifier: AGPL-3.0-only

use super::block_matcher::BlockVector;
use super::vector::Vec2;

const MINIMUM_INLIERS: usize = 6;
const TOLERANCES: [f32; 6] = [16.0, 10.0, 6.0, 4.0, 3.0, 3.0];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RigidMotion {
    pub shift: Vec2,
    pub angle: f32,
    pub support: f32,
}

impl Default for RigidMotion {
    fn default() -> Self {
        Self {
            shift: Vec2::ZERO,
            angle: 0.0,
            support: 1.0,
        }
    }
}

impl RigidMotion {
    pub(super) fn fit(vectors: &[BlockVector]) -> Option<Self> {
        if vectors.len() < MINIMUM_INLIERS {
            return None;
        }
        let mut motion = Self {
            shift: Vec2::new(
                median(vectors.iter().map(|vector| vector.motion.x).collect()),
                median(vectors.iter().map(|vector| vector.motion.y).collect()),
            ),
            ..Self::default()
        };
        let mut inliers = 0;
        for tolerance in TOLERANCES {
            let weights: Vec<f32> = vectors
                .iter()
                .map(|vector| inlier_weight(vector, &motion, tolerance))
                .collect();
            inliers = weights.iter().filter(|weight| **weight > 0.0).count();
            if inliers < MINIMUM_INLIERS {
                return None;
            }
            motion = solve(vectors, &weights);
        }
        motion.support = inliers as f32 / vectors.len() as f32;
        Some(motion)
    }

    pub(super) fn motion_at(&self, position: Vec2) -> Vec2 {
        self.shift + self.angle * Vec2::new(-position.y, position.x)
    }
}

fn inlier_weight(vector: &BlockVector, motion: &RigidMotion, tolerance: f32) -> f32 {
    let error = vector.motion - motion.motion_at(vector.position);
    let distance = (error.x * error.x + error.y * error.y).sqrt() / tolerance;
    if distance < 1.0 {
        (1.0 - distance * distance) * (1.0 - distance * distance)
    } else {
        0.0
    }
}

fn solve(vectors: &[BlockVector], weights: &[f32]) -> RigidMotion {
    let total: f32 = weights.iter().sum();
    let mut centre = Vec2::ZERO;
    let mut mean = Vec2::ZERO;
    for (vector, weight) in vectors.iter().zip(weights) {
        centre += vector.position * (weight / total);
        mean += vector.motion * (weight / total);
    }
    let mut cross = 0.0_f32;
    let mut spread = 0.0_f32;
    for (vector, weight) in vectors.iter().zip(weights) {
        let position = vector.position - centre;
        let motion = vector.motion - mean;
        cross += weight * (position.x * motion.y - position.y * motion.x);
        spread += weight * (position.x * position.x + position.y * position.y);
    }
    let angle = if spread > 0.0 { cross / spread } else { 0.0 };
    RigidMotion {
        shift: mean - angle * Vec2::new(-centre.y, centre.x),
        angle,
        support: 1.0,
    }
}

fn median(mut values: Vec<f32>) -> f32 {
    values.sort_by(f32::total_cmp);
    values.get(values.len() / 2).copied().unwrap_or(0.0)
}
