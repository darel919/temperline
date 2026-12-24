// SPDX-License-Identifier: AGPL-3.0-only

use super::planes::PlaneSet;
use crate::{Channels, EngineError, FilterBackend};

pub(crate) struct ColourCleanup<I> {
    field_step: usize,
    pub calm: [I; 2],
}

impl<I> ColourCleanup<I> {
    pub fn new<B: FilterBackend<Image = I>>(
        backend: &mut B,
        width: usize,
        height: usize,
        field_step: usize,
    ) -> Result<Self, EngineError> {
        let mut image = || backend.create_image(width / 2, height / 2, Channels::One);
        Ok(Self {
            field_step,
            calm: [image()?, image()?],
        })
    }

    pub fn clean<B: FilterBackend<Image = I>>(&mut self, backend: &mut B, planes: &PlaneSet<I>) {
        let [cb, cr] = &mut self.calm;
        backend.calm_colour(planes.refs(), self.field_step, [cb, cr]);
    }
}
