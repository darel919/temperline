// SPDX-License-Identifier: AGPL-3.0-only

use super::planes::{Layer, MAXIMUM_REFERENCES, PYRAMID_LEVELS, PlaneSet, vector_image};
use crate::{
    Channels, EngineError, FilterBackend, FusionParameters, FusionReference, SearchMode,
    SearchParameters,
};

const PENALTY: f32 = 0.0004;
const COMB_THRESHOLD: f32 = 0.15;
const DISTANCE_WEIGHTS: [f32; 3] = [1.0, 0.7, 0.45];

pub(crate) fn distance_weight(distance: i32) -> f32 {
    let nearest = (distance.unsigned_abs() as usize).clamp(1, DISTANCE_WEIGHTS.len());
    DISTANCE_WEIGHTS[nearest - 1]
}

pub(crate) struct Reference<'a, I> {
    pub layer: &'a Layer<I>,
    pub parity: usize,
    pub distance: i32,
}

pub(crate) struct MotionWorkspace<I> {
    levels: Vec<Vec<I>>,
    fused: [I; 2],
}

impl<I> MotionWorkspace<I> {
    pub fn new<B: FilterBackend<Image = I>>(
        backend: &mut B,
        width: usize,
        height: usize,
    ) -> Result<Self, EngineError> {
        let levels = (0..MAXIMUM_REFERENCES)
            .map(|_| {
                (0..PYRAMID_LEVELS)
                    .map(|level| vector_image(backend, width >> level, height >> level))
                    .collect()
            })
            .collect::<Result<_, _>>()?;
        let fused = [
            backend.create_image(width, height, Channels::Two)?,
            backend.create_image(width / 2, height / 2, Channels::Two)?,
        ];
        Ok(Self { levels, fused })
    }

    pub fn finest(&self) -> impl Iterator<Item = &I> {
        self.levels.iter().filter_map(|levels| levels.first())
    }

    pub fn search<B: FilterBackend<Image = I>>(
        &mut self,
        backend: &mut B,
        target: &Layer<I>,
        references: &[Reference<'_, I>],
        mut keep: Option<&mut [I]>,
    ) {
        for level in (0..PYRAMID_LEVELS).rev() {
            let parameters = level_parameters(level);
            for (slot, (reference, levels)) in references.iter().zip(&mut self.levels).enumerate() {
                let (finer, coarser) = levels.split_at_mut(level + 1);
                let seeds = coarser.first();
                let kept = keep
                    .as_deref_mut()
                    .filter(|_| level == 0)
                    .and_then(|images| images.get_mut(slot));
                let Some(vectors) = kept.or_else(|| finer.last_mut()) else {
                    continue;
                };
                let (current, other) = (&target.pyramid[level], &reference.layer.pyramid[level]);
                backend.search_motion(current, other, seeds, &parameters, vectors);
            }
        }
    }

    pub fn refine<B: FilterBackend<Image = I>>(
        &mut self,
        backend: &mut B,
        target: &Layer<I>,
        references: &[Reference<'_, I>],
        seeds: &[&I],
    ) {
        let parameters = SearchParameters {
            mode: SearchMode::Refine,
            integer_steps: 1,
            fractional_steps: 2,
            penalty: PENALTY,
        };
        for ((reference, levels), seed) in references.iter().zip(&mut self.levels).zip(seeds) {
            let (current, other) = (&target.pyramid[0], &reference.layer.pyramid[0]);
            backend.search_motion(current, other, Some(seed), &parameters, &mut levels[0]);
        }
    }

    pub fn fuse<B: FilterBackend<Image = I>>(
        &mut self,
        backend: &mut B,
        guess: &PlaneSet<I>,
        parity: usize,
        references: &[Reference<'_, I>],
        kept: Option<&[I]>,
        output: &mut PlaneSet<I>,
    ) {
        for (index, (known, target)) in guess.planes.iter().zip(&mut output.planes).enumerate() {
            let inputs: Vec<_> = references
                .iter()
                .enumerate()
                .filter_map(|(slot, reference)| {
                    let vectors = match kept {
                        Some(images) => images.get(slot)?,
                        None => self.levels.get(slot)?.first()?,
                    };
                    Some(FusionReference {
                        plane: &reference.layer.set.planes[index],
                        vectors,
                        parity: reference.parity,
                        distance: reference.distance,
                        weight: distance_weight(reference.distance),
                    })
                })
                .collect();
            let fused = &mut self.fused[index.min(1)];
            backend.fuse(known, &inputs, &fusion_parameters(parity, index), fused);
            backend.comb_check(fused, known, parity, COMB_THRESHOLD, target);
        }
    }
}

fn level_parameters(level: usize) -> SearchParameters {
    let coarsest = level == PYRAMID_LEVELS - 1;
    SearchParameters {
        mode: if coarsest {
            SearchMode::Coarsest
        } else {
            SearchMode::Descend
        },
        integer_steps: if coarsest {
            4
        } else if level == 0 {
            1
        } else {
            2
        },
        fractional_steps: if level == 0 { 2 } else { 0 },
        penalty: PENALTY,
    }
}

fn fusion_parameters(parity: usize, plane: usize) -> FusionParameters {
    FusionParameters {
        parity,
        plane_scale: if plane == 0 { 1.0 } else { 2.0 },
        block_sigma: 0.022,
        local_sigma: 0.12,
        spatial_weight: 0.006,
    }
}
