// SPDX-License-Identifier: AGPL-3.0-only

mod calm;
mod colour;
mod deinterlace;
mod detail;
mod detail_correct;
mod detail_residual;
mod fusion;
#[cfg(test)]
mod golden;
mod image;
mod lanes;
mod motion_at;
mod output;
mod pool;
mod resample;
mod sample;
mod search;
mod spline;
mod steady;
mod stillness;
mod threads;
mod warp;

use std::future::Future;

use temperline_colour::ColourTable;
use temperline_model::Plane;

pub use image::CpuImage;

use crate::{
    Channels, DetailObservation, EngineError, FilterBackend, FusionParameters, FusionReference,
    PlaneKind, ResidualParameters, ScaleParameters, SearchParameters, SteadyReference,
    StoredPlanes, WarpParameters,
};

#[derive(Default)]
pub struct CpuBackend {
    table: Vec<[f32; 3]>,
}

impl CpuBackend {
    pub fn new() -> Self {
        Self::default()
    }
}

pub struct CpuPending(StoredPlanes);

impl FilterBackend for CpuBackend {
    type Image = CpuImage;
    type Pending = CpuPending;

    fn create_image(
        &mut self,
        width: usize,
        height: usize,
        channels: Channels,
    ) -> Result<CpuImage, EngineError> {
        Ok(CpuImage::new(width, height, channels))
    }

    fn upload(&mut self, plane: &Plane, target: &mut CpuImage) {
        for (value, &code) in target.data.iter_mut().zip(&plane.samples) {
            *value = f32::from(code) / 255.0;
        }
    }

    fn spatial_guess(
        &mut self,
        woven: &CpuImage,
        parity: usize,
        kind: PlaneKind,
        target: &mut CpuImage,
    ) {
        deinterlace::spatial_guess(woven, parity, kind, target);
    }

    fn smooth_vertical(&mut self, source: &CpuImage, target: &mut CpuImage) {
        deinterlace::smooth_vertical(source, target);
    }

    fn downsample(&mut self, source: &CpuImage, target: &mut CpuImage) {
        deinterlace::downsample(source, target);
    }

    fn search_motion(
        &mut self,
        current: &CpuImage,
        reference: &CpuImage,
        seeds: Option<&CpuImage>,
        parameters: &SearchParameters,
        vectors: &mut CpuImage,
    ) {
        search::search_motion(current, reference, seeds, parameters, vectors);
    }

    fn fuse(
        &mut self,
        guess: &CpuImage,
        references: &[FusionReference<'_, CpuImage>],
        parameters: &FusionParameters,
        target: &mut CpuImage,
    ) {
        fusion::fuse(guess, references, parameters, target);
    }

    fn comb_check(
        &mut self,
        fused: &CpuImage,
        guess: &CpuImage,
        parity: usize,
        threshold: f32,
        target: &mut CpuImage,
    ) {
        fusion::comb_check(fused, guess, parity, threshold, target);
    }

    fn calm_colour(
        &mut self,
        planes: [&CpuImage; 3],
        field_step: usize,
        targets: [&mut CpuImage; 2],
    ) {
        let [cb, cr] = targets;
        calm::calm_colour(planes, field_step, [cb, cr]);
    }

    fn begin_steady(&mut self, chroma: [&CpuImage; 2], accumulator: &mut CpuImage) {
        steady::begin_steady(chroma, accumulator);
    }

    fn accumulate_steady(
        &mut self,
        current: [&CpuImage; 3],
        reference: &SteadyReference<'_, CpuImage>,
        previous: &CpuImage,
        accumulator: &mut CpuImage,
    ) {
        steady::accumulate_steady(current, reference, previous, accumulator);
    }

    fn resolve_steady(&mut self, accumulator: &CpuImage, targets: [&mut CpuImage; 2]) {
        let [cb, cr] = targets;
        steady::resolve_steady(accumulator, [cb, cr]);
    }

    fn detail_residual(
        &mut self,
        estimate: &CpuImage,
        field: &CpuImage,
        vectors: Option<&CpuImage>,
        parameters: &ResidualParameters,
        residual: &mut CpuImage,
    ) {
        detail_residual::detail_residual(estimate, field, vectors, parameters, residual);
    }

    fn detail_trust(&mut self, residual: &CpuImage, trusted: &mut CpuImage) {
        detail::detail_trust(residual, trusted);
    }

    fn detail_correct(
        &mut self,
        estimate: &CpuImage,
        observations: &[DetailObservation<'_, CpuImage>],
        factor: [f32; 2],
        target: &mut CpuImage,
    ) {
        detail_correct::detail_correct(estimate, observations, factor, target);
    }

    fn detail_range(&mut self, initial: &CpuImage, range: &mut CpuImage) {
        detail::detail_range(initial, range);
    }

    fn detail_limit(&mut self, estimate: &CpuImage, range: &CpuImage, target: &mut CpuImage) {
        detail::detail_limit(estimate, range, target);
    }

    fn set_colour_table(&mut self, table: &ColourTable) {
        self.table.clone_from(&table.values);
    }

    fn apply_colour(&mut self, planes: [&CpuImage; 3], luma: &mut CpuImage, chroma: &mut CpuImage) {
        colour::apply_colour(&self.table, planes, luma, chroma);
    }

    fn resample(&mut self, source: &CpuImage, parameters: ScaleParameters, target: &mut CpuImage) {
        resample::resample(source, parameters, target);
    }

    fn warp(&mut self, source: &CpuImage, parameters: &WarpParameters, target: &mut CpuImage) {
        warp::warp(source, parameters, target);
    }

    fn sharpen(&mut self, source: &CpuImage, strength: f32, noise: f32, target: &mut CpuImage) {
        output::sharpen(source, strength, noise, target);
    }

    fn store(
        &mut self,
        luma: &CpuImage,
        chroma: &CpuImage,
        ten_bit: bool,
    ) -> Result<CpuPending, EngineError> {
        Ok(CpuPending(StoredPlanes {
            luma: output::quantise(luma, ten_bit),
            chroma: output::quantise(chroma, ten_bit),
        }))
    }

    fn read_back(
        &mut self,
        pending: CpuPending,
    ) -> impl Future<Output = Result<StoredPlanes, EngineError>> {
        std::future::ready(Ok(pending.0))
    }
}
