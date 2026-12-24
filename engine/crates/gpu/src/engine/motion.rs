// SPDX-License-Identifier: AGPL-3.0-only

use super::planes::PlaneSet;
use crate::{FilterBackend, FusionInput, FusionParameters, FusionReference, SteadyReference};

const BLOCK_SIGMA: f32 = 0.026;
const LOCAL_SIGMA: f32 = 0.16;
const SPATIAL_WEIGHT: f32 = 0.005;
const COMB_THRESHOLD: f32 = 0.15;
const DISTANCE_WEIGHTS: [f32; 3] = [1.0, 0.7, 0.45];
const LUMA: usize = 0;
const CB: usize = 1;
const CR: usize = 2;

fn distance_weight(distance: i32) -> f32 {
    let nearest = (distance.unsigned_abs() as usize).clamp(1, DISTANCE_WEIGHTS.len());
    DISTANCE_WEIGHTS[nearest - 1]
}

pub(crate) struct Reference<'a, I> {
    pub planes: [&'a I; 3],
    pub parity: usize,
    pub distance: i32,
}

pub(crate) fn steady_references<'a, I>(
    references: &[Reference<'a, I>],
    vectors: &[&'a I],
) -> Vec<SteadyReference<'a, I>> {
    references
        .iter()
        .zip(vectors)
        .map(|(reference, vectors)| SteadyReference {
            planes: reference.planes,
            vectors,
            parity: reference.parity,
            weight: distance_weight(reference.distance),
        })
        .collect()
}

pub(crate) fn fuse_luma<B: FilterBackend>(
    backend: &mut B,
    guess: &PlaneSet<B::Image>,
    parity: usize,
    references: &[Reference<'_, B::Image>],
    vectors: &[B::Image],
    target: &mut B::Image,
) {
    let inputs = inputs(LUMA, references, vectors);
    let input = FusionInput {
        guess: &guess.planes[LUMA],
        references: &inputs,
    };
    backend.deinterlace(&input, &fusion_parameters(parity, 1.0), target);
}

pub(crate) fn fuse_chroma<B: FilterBackend>(
    backend: &mut B,
    guess: &PlaneSet<B::Image>,
    parity: usize,
    references: &[Reference<'_, B::Image>],
    vectors: &[B::Image],
    targets: [&mut B::Image; 2],
) {
    let planes = [CB, CR].map(|plane| (plane, inputs(plane, references, vectors)));
    let inputs = planes.each_ref().map(|(plane, inputs)| FusionInput {
        guess: &guess.planes[*plane],
        references: inputs,
    });
    backend.deinterlace_pair(&inputs, &fusion_parameters(parity, 2.0), targets);
}

fn inputs<'a, I>(
    plane: usize,
    references: &'a [Reference<'a, I>],
    vectors: &'a [I],
) -> Vec<FusionReference<'a, I>> {
    references
        .iter()
        .zip(vectors)
        .map(|(reference, vectors)| FusionReference {
            plane: reference.planes[plane],
            vectors,
            parity: reference.parity,
            distance: reference.distance,
            weight: distance_weight(reference.distance),
        })
        .collect()
}

fn fusion_parameters(parity: usize, plane_scale: f32) -> FusionParameters {
    FusionParameters {
        parity,
        plane_scale,
        block_sigma: BLOCK_SIGMA,
        local_sigma: LOCAL_SIGMA,
        spatial_weight: SPATIAL_WEIGHT,
        comb_threshold: COMB_THRESHOLD,
    }
}
