// SPDX-License-Identifier: AGPL-3.0-only

use super::detail::{DetailInput, DetailRecovery};
use super::motion::steady_references;
use crate::{Channels, EngineConfiguration, EngineError, FilterBackend, SteadyLumaParameters};

const UPSCALE_SHARE: f32 = 0.35;
const FAINT_GRAIN: f32 = 1.7 / 255.0;
const STRENGTH_PER_GRAIN: f32 = 12.0;
const GENTLEST: f32 = 6.0 / 255.0;
const STRONGEST: f32 = 30.0 / 255.0;

fn steadying(grain: f32) -> SteadyLumaParameters {
    let strength = GENTLEST + STRENGTH_PER_GRAIN * (grain - FAINT_GRAIN);
    let strength = strength.clamp(GENTLEST, STRONGEST);
    SteadyLumaParameters {
        patch_sigma: strength * 0.5,
        point_sigma: strength,
        block_sigma: strength * 0.75,
    }
}

struct Picture<I> {
    luma: I,
    chroma: [I; 2],
}

pub(crate) struct Restoration<I> {
    accumulators: [I; 2],
    steady_luma: I,
    detail: DetailRecovery<I>,
    pictures: Vec<Picture<I>>,
    next: usize,
    upscaled: Option<I>,
}

impl<I> Restoration<I> {
    pub fn new<B: FilterBackend<Image = I>>(
        backend: &mut B,
        configuration: &EngineConfiguration,
    ) -> Result<Self, EngineError> {
        let (source, target) = (configuration.source, configuration.detail_raster());
        let hold = if target == source {
            0
        } else {
            backend.prepare_upscale(source)
        };
        let detail = DetailRecovery::new(backend, source, target)?;
        let mut image = |width, height, channels| backend.create_image(width, height, channels);
        let (across, down) = (source.width / 2, source.height / 2);
        let mut picture = || {
            Ok(Picture {
                luma: image(target.width, target.height, Channels::One)?,
                chroma: [
                    image(across, down, Channels::One)?,
                    image(across, down, Channels::One)?,
                ],
            })
        };
        let pictures = (0..=hold).map(|_| picture()).collect::<Result<_, _>>()?;
        Ok(Self {
            accumulators: [
                image(across, down, Channels::Four)?,
                image(across, down, Channels::Four)?,
            ],
            steady_luma: image(source.width, source.height, Channels::One)?,
            detail,
            pictures,
            next: 0,
            upscaled: (hold > 0)
                .then(|| image(target.width, target.height, Channels::One))
                .transpose()?,
        })
    }

    pub fn hold(&self) -> usize {
        self.pictures.len() - 1
    }

    pub fn restore<B: FilterBackend<Image = I>>(
        &mut self,
        backend: &mut B,
        planes: [&I; 3],
        input: &DetailInput<'_, I>,
    ) -> usize {
        let index = self.next;
        self.next = (index + 1) % self.pictures.len();
        let picture = &mut self.pictures[index];
        let references = steady_references(input.references, input.vectors);
        let [cb, cr] = &mut picture.chroma;
        backend.steady(planes, &references, &mut self.accumulators, [cb, cr]);
        let strength = steadying(input.grain);
        backend.steady_luma(planes[0], &references, &strength, &mut self.steady_luma);
        let luma = &self.steady_luma;
        if self.upscaled.is_some() {
            let [cb, cr] = &picture.chroma;
            backend.begin_upscale([luma, cb, cr]);
        }
        self.detail.recover(backend, luma, input, &mut picture.luma);
        index
    }

    pub fn finish<B: FilterBackend<Image = I>>(&mut self, backend: &mut B, index: usize) {
        if let Some(upscaled) = &mut self.upscaled {
            backend.blend_upscale(&self.pictures[index].luma, UPSCALE_SHARE, upscaled);
        }
    }

    pub fn planes(&self, index: usize) -> [&I; 3] {
        let Picture { luma, chroma } = &self.pictures[index];
        let [cb, cr] = chroma;
        [self.upscaled.as_ref().unwrap_or(luma), cb, cr]
    }
}

#[cfg(test)]
#[path = "../../tests/support/footage.rs"]
mod footage;

#[cfg(test)]
mod tests {
    use std::future::Future;
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    use temperline_model::ScanType;

    use super::footage::{PAL, chart, frame_period};
    use super::*;
    use crate::{CpuBackend, DetailLevel, VideoEngine};

    fn now<F: Future>(future: F) -> F::Output {
        let mut context = Context::from_waker(Waker::noop());
        match pin!(future).poll(&mut context) {
            Poll::Ready(value) => value,
            Poll::Pending => panic!("the CPU backend never waits"),
        }
    }

    #[test]
    fn a_reused_picture_is_never_shown_again() -> Result<(), EngineError> {
        let raster = PAL;
        let mut engine = VideoEngine::new(
            CpuBackend::new(),
            EngineConfiguration {
                source: raster,
                output: raster,
                scan: ScanType::TopFirst,
                ten_bit: false,
                detail: DetailLevel::Off,
                draft: false,
                remaster: true,
            },
        )?;
        let held = Restoration::new(&mut engine.backend, &engine.configuration)?.pictures;
        if let Some(restoration) = &mut engine.restoration {
            restoration.pictures.extend(held);
        }
        let input = chart(raster, 16, 3);
        for frame in &input[..8] {
            now(engine.process(frame, frame_period(), None))?;
        }
        let shown = now(engine.render_last_again())?;
        engine.reset();
        for frame in &input[8..] {
            if !now(engine.process(frame, frame_period(), None))?.is_empty() {
                break;
            }
            let again = now(engine.render_last_again())?;
            assert!(again.is_none() || again == shown);
        }
        Ok(())
    }
}
