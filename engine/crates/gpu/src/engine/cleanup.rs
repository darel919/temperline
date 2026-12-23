// SPDX-License-Identifier: AGPL-3.0-only

use super::motion::{Reference, distance_weight};
use super::planes::PlaneSet;
use crate::{Channels, EngineError, FilterBackend, SteadyReference};

pub(crate) struct ColourCleanup<I> {
    field_step: usize,
    pub calm: [I; 2],
    pub steady: [I; 2],
    accumulators: [I; 2],
}

impl<I> ColourCleanup<I> {
    pub fn new<B: FilterBackend<Image = I>>(
        backend: &mut B,
        width: usize,
        height: usize,
        field_step: usize,
    ) -> Result<Self, EngineError> {
        let mut image = |channels| backend.create_image(width / 2, height / 2, channels);
        Ok(Self {
            field_step,
            calm: [image(Channels::One)?, image(Channels::One)?],
            steady: [image(Channels::One)?, image(Channels::One)?],
            accumulators: [image(Channels::Four)?, image(Channels::Four)?],
        })
    }

    pub fn clean<B: FilterBackend<Image = I>>(&mut self, backend: &mut B, planes: &PlaneSet<I>) {
        let [cb, cr] = &mut self.calm;
        backend.calm_colour(planes.refs(), self.field_step, [cb, cr]);
    }

    pub fn steady<B: FilterBackend<Image = I>>(
        &mut self,
        backend: &mut B,
        planes: &PlaneSet<I>,
        references: &[Reference<'_, I>],
        vectors: &[&I],
    ) -> bool {
        if references.is_empty() {
            return false;
        }
        let inputs: Vec<_> = references
            .iter()
            .zip(vectors)
            .map(|(reference, vectors)| SteadyReference {
                planes: reference.layer.set.refs(),
                vectors: *vectors,
                parity: reference.parity,
                weight: distance_weight(reference.distance),
            })
            .collect();
        let [cb, cr] = &mut self.steady;
        backend.steady(planes.refs(), &inputs, &mut self.accumulators, [cb, cr]);
        true
    }
}
