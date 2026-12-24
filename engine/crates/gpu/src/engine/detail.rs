// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::Raster;

use super::motion::Reference;
use super::planes::MAXIMUM_REFERENCES;
use super::window::REACH;
use crate::{
    Channels, DetailObservation, EngineError, FilterBackend, ResidualParameters, ScaleParameters,
};

const PASSES: usize = 2;
const DETAIL_REFERENCES: [usize; PASSES] = [2 * REACH, 0];
const OBSERVATIONS: usize = MAXIMUM_REFERENCES + 1;

pub(crate) struct DetailRecovery<I> {
    factor: [f32; 2],
    rows: I,
    initial: I,
    estimates: [I; PASSES],
    residuals: Vec<I>,
    trusted: Vec<I>,
    range: I,
}

pub(crate) struct DetailInput<'a, I> {
    pub parity: usize,
    pub references: &'a [Reference<'a, I>],
    pub vectors: &'a [&'a I],
    pub grain: f32,
}

impl<I> DetailInput<'_, I> {
    fn nearest(&self, count: usize) -> Self {
        let count = count.min(self.references.len()).min(self.vectors.len());
        Self {
            references: &self.references[..count],
            vectors: &self.vectors[..count],
            ..*self
        }
    }
}

impl<I> DetailRecovery<I> {
    pub fn new<B: FilterBackend<Image = I>>(
        backend: &mut B,
        source: Raster,
        target: Raster,
    ) -> Result<Self, EngineError> {
        let mut image = |width, height, channels| backend.create_image(width, height, channels);
        let half = source.height / 2;
        Ok(Self {
            factor: [
                target.width as f32 / source.width as f32,
                target.height as f32 / source.height as f32,
            ],
            rows: image(target.width, source.height, Channels::One)?,
            initial: image(target.width, target.height, Channels::One)?,
            estimates: [
                image(target.width, target.height, Channels::One)?,
                image(target.width, target.height, Channels::One)?,
            ],
            residuals: (0..OBSERVATIONS)
                .map(|_| image(source.width, half, Channels::Two))
                .collect::<Result<_, _>>()?,
            trusted: (1..OBSERVATIONS)
                .map(|_| image(source.width, half, Channels::Two))
                .collect::<Result<_, _>>()?,
            range: image(target.width, target.height, Channels::Two)?,
        })
    }

    pub fn recover<B: FilterBackend<Image = I>>(
        &mut self,
        backend: &mut B,
        luma: &I,
        input: &DetailInput<'_, I>,
        target: &mut I,
    ) {
        resample_up(
            backend,
            luma,
            &mut self.rows,
            &mut self.initial,
            self.factor,
        );
        let [first, second] = &mut self.estimates;
        let mut pass = Pass {
            factor: self.factor,
            luma,
            residuals: &mut self.residuals,
            trusted: &mut self.trusted,
        };
        let [wide, narrow] = DETAIL_REFERENCES.map(|count| input.nearest(count));
        pass.run(backend, &wide, &self.initial, first);
        pass.run(backend, &narrow, first, second);
        backend.detail_range(&self.initial, &mut self.range);
        backend.detail_limit(second, &self.range, target);
    }
}

fn resample_up<B: FilterBackend>(
    backend: &mut B,
    source: &B::Image,
    rows: &mut B::Image,
    target: &mut B::Image,
    factor: [f32; 2],
) {
    let horizontal = ScaleParameters {
        scale: factor[0].recip(),
        offset: 0.0,
        vertical: false,
    };
    let vertical = ScaleParameters {
        scale: factor[1].recip(),
        offset: 0.0,
        vertical: true,
    };
    backend.resample(source, horizontal, rows);
    backend.resample(rows, vertical, target);
}

struct Pass<'a, I> {
    factor: [f32; 2],
    luma: &'a I,
    residuals: &'a mut [I],
    trusted: &'a mut [I],
}

impl<I> Pass<'_, I> {
    fn run<B: FilterBackend<Image = I>>(
        &mut self,
        backend: &mut B,
        input: &DetailInput<'_, I>,
        estimate: &I,
        target: &mut I,
    ) {
        self.compare(backend, input, estimate);
        let own = DetailObservation {
            residual: &self.residuals[0],
            vectors: None,
            parity: input.parity,
        };
        let borrowed = input
            .references
            .iter()
            .zip(input.vectors)
            .zip(self.trusted.iter())
            .map(|((reference, vectors), trusted)| DetailObservation {
                residual: trusted,
                vectors: Some(*vectors),
                parity: reference.parity,
            });
        let observations: Vec<_> = std::iter::once(own).chain(borrowed).collect();
        backend.detail_correct(estimate, &observations, self.factor, target);
    }

    fn compare<B: FilterBackend<Image = I>>(
        &mut self,
        backend: &mut B,
        input: &DetailInput<'_, I>,
        estimate: &I,
    ) {
        let parameters = |parity| ResidualParameters {
            parity,
            factor_x: self.factor[0],
            factor_y: self.factor[1],
        };
        backend.detail_residual(
            estimate,
            self.luma,
            None,
            &parameters(input.parity),
            &mut self.residuals[0],
        );
        let others = input.references.iter().zip(input.vectors);
        for ((reference, vectors), residual) in others.zip(self.residuals.iter_mut().skip(1)) {
            let parameters = parameters(reference.parity);
            backend.detail_residual(
                estimate,
                reference.planes[0],
                Some(vectors),
                &parameters,
                residual,
            );
        }
        let compared = self.residuals.iter().skip(1).take(input.references.len());
        for (residual, trusted) in compared.zip(self.trusted.iter_mut()) {
            backend.detail_trust(residual, trusted);
        }
    }
}
