// SPDX-License-Identifier: AGPL-3.0-only

use std::num::NonZeroUsize;
use std::thread;

use super::block_matcher::{self, BlockVector};
use super::direct_aligner;
use super::motion_thumbnail::{MotionThumbnail, REDUCTION};
use super::rigid_motion::RigidMotion;
use super::vector::Vec2;

pub(super) fn measure_batch(
    images: &[MotionThumbnail],
    carried: usize,
    size: Vec2,
    pixel_aspect: f32,
) -> Vec<Vec<Option<RigidMotion>>> {
    let fresh = images.len().saturating_sub(carried);
    if fresh == 0 {
        return Vec::new();
    }
    let workers = thread::available_parallelism()
        .map_or(1, NonZeroUsize::get)
        .min(fresh);
    let measure = |start: usize, end: usize| {
        (start..end)
            .map(|index| motions_at(images, index, size, pixel_aspect))
            .collect::<Vec<_>>()
    };
    if workers == 1 {
        return measure(carried, images.len());
    }
    let chunk = fresh.div_ceil(workers);
    thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|worker| {
                let start = (carried + worker * chunk).min(images.len());
                let end = (start + chunk).min(images.len());
                scope.spawn(move || measure(start, end))
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| match handle.join() {
                Ok(part) => part,
                Err(panic) => std::panic::resume_unwind(panic),
            })
            .collect()
    })
}

fn motions_at(
    images: &[MotionThumbnail],
    index: usize,
    size: Vec2,
    pixel_aspect: f32,
) -> Vec<Option<RigidMotion>> {
    let current = &images[index];
    images[index.saturating_sub(2)..index]
        .iter()
        .rev()
        .map(|earlier| motion_between(earlier, current, size, pixel_aspect))
        .collect()
}

fn motion_between(
    before: &MotionThumbnail,
    after: &MotionThumbnail,
    size: Vec2,
    pixel_aspect: f32,
) -> Option<RigidMotion> {
    let scale = REDUCTION as f32;
    let aspect = Vec2::new(pixel_aspect, 1.0);
    let offset = after.origin - before.origin;
    let vectors: Vec<BlockVector> = block_matcher::vectors(before, after)
        .into_iter()
        .map(|vector| BlockVector {
            position: (vector.position * scale + before.origin - size / 2.0) * aspect,
            motion: (vector.motion * scale + offset) * aspect,
        })
        .collect();
    RigidMotion::fit(&vectors)
        .map(|motion| direct_aligner::refine(motion, before, after, size, pixel_aspect))
}
