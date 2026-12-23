// SPDX-License-Identifier: AGPL-3.0-only

use crate::{Channels, EngineError, FilterBackend};

pub(crate) const PYRAMID_LEVELS: usize = 4;
pub(crate) const MAXIMUM_REFERENCES: usize = 6;

pub(crate) struct PlaneSet<I> {
    pub planes: [I; 3],
}

impl<I> PlaneSet<I> {
    pub fn new<B: FilterBackend<Image = I>>(
        backend: &mut B,
        width: usize,
        height: usize,
    ) -> Result<Self, EngineError> {
        let luma = backend.create_image(width, height, Channels::One)?;
        let cb = backend.create_image(width / 2, height / 2, Channels::One)?;
        let cr = backend.create_image(width / 2, height / 2, Channels::One)?;
        Ok(Self {
            planes: [luma, cb, cr],
        })
    }

    pub fn luma(&self) -> &I {
        &self.planes[0]
    }

    pub fn refs(&self) -> [&I; 3] {
        let [luma, cb, cr] = &self.planes;
        [luma, cb, cr]
    }
}

pub(crate) struct Layer<I> {
    pub set: PlaneSet<I>,
    pub pyramid: Vec<I>,
}

impl<I> Layer<I> {
    pub fn new<B: FilterBackend<Image = I>>(
        backend: &mut B,
        width: usize,
        height: usize,
    ) -> Result<Self, EngineError> {
        let set = PlaneSet::new(backend, width, height)?;
        let pyramid = (0..PYRAMID_LEVELS)
            .map(|level| backend.create_image(width >> level, height >> level, Channels::One))
            .collect::<Result<_, _>>()?;
        Ok(Self { set, pyramid })
    }

    pub fn build_pyramid<B: FilterBackend<Image = I>>(&mut self, backend: &mut B) {
        backend.smooth_vertical(&self.set.planes[0], &mut self.pyramid[0]);
        for level in 1..self.pyramid.len() {
            let (above, below) = self.pyramid.split_at_mut(level);
            backend.downsample(&above[level - 1], &mut below[0]);
        }
    }
}

pub(crate) fn vector_image<B: FilterBackend>(
    backend: &mut B,
    width: usize,
    height: usize,
) -> Result<B::Image, EngineError> {
    backend.create_image(width.div_ceil(8), height.div_ceil(8), Channels::Four)
}
