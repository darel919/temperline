// SPDX-License-Identifier: AGPL-3.0-only

use std::future::Future;

use temperline_colour::ColourTable;
use temperline_gpu::{
    Channels, DetailObservation, EngineError, FilterBackend, FusionInput, FusionParameters,
    FusionReference, PlaneKind, ResidualParameters, ScaleParameters, SteadyLumaParameters,
    SteadyReference, StoredPlanes, WarpParameters,
};
use temperline_model::Plane;
use wgpu::TextureFormat;

use crate::image::{WgpuImage, float_format};
use crate::kernel::Kernel;
use crate::recorder::{Parameters, parameters};
use crate::{WgpuBackend, WgpuPending};

const REFERENCES: usize = 6;
const OBSERVATIONS: usize = 7;
const PIPELINE_DEPTH: usize = 3;

fn flag(value: bool) -> f32 {
    f32::from(u8::from(value))
}

fn parity_of(parity: usize) -> Parameters {
    parameters(&[[parity as f32, 0.0, 0.0, 0.0]])
}

fn fusion_values(
    references: &[FusionReference<'_, WgpuImage>],
    settings: &FusionParameters,
) -> Parameters {
    let mut values = parameters(&[
        [
            settings.parity as f32,
            settings.plane_scale,
            settings.block_sigma,
            settings.local_sigma,
        ],
        [
            settings.spatial_weight,
            references.len() as f32,
            settings.comb_threshold,
            0.0,
        ],
    ]);
    for (slot, item) in values.iter_mut().skip(2).zip(references) {
        *slot = [item.parity as f32, item.distance as f32, item.weight, 0.0];
    }
    values
}

impl WgpuBackend {
    fn fuse_plane(
        &mut self,
        kernel: Kernel,
        input: &FusionInput<'_, WgpuImage>,
        settings: &FusionParameters,
        target: &WgpuImage,
    ) {
        let dummy = self.dummy.clone();
        let references = &input.references[..input.references.len().min(REFERENCES)];
        let mut inputs = [&dummy; 1 + 2 * REFERENCES];
        inputs[0] = input.guess;
        for (slot, item) in references.iter().enumerate() {
            inputs[1 + slot] = item.plane;
            inputs[1 + REFERENCES + slot] = item.vectors;
        }
        let values = fusion_values(references, settings);
        self.run(kernel, &inputs, &values, &[target]);
    }
}

impl FilterBackend for WgpuBackend {
    type Image = WgpuImage;
    type Pending = WgpuPending;

    fn create_image(
        &mut self,
        width: usize,
        height: usize,
        channels: Channels,
    ) -> Result<WgpuImage, EngineError> {
        let largest = self.gpu.device.limits().max_texture_dimension_2d as usize;
        if width == 0 || height == 0 || width > largest || height > largest {
            return Err(EngineError::AllocationFailed);
        }
        self.gpu.check()?;
        Ok(self.texture((width, height), float_format(channels)))
    }

    fn pipeline_depth(&self) -> usize {
        PIPELINE_DEPTH
    }

    fn submit(&mut self) {
        WgpuBackend::submit(self);
    }

    fn write_vectors(&mut self, vectors: &[[f32; 4]], target: &mut WgpuImage) {
        self.write_motion(vectors, target);
    }

    fn upload(&mut self, plane: &Plane, target: &mut WgpuImage) {
        self.submit();
        if target.format() != TextureFormat::R8Unorm {
            *target = self.texture((target.width, target.height), TextureFormat::R8Unorm);
        }
        if plane.samples.len() == target.width * target.height {
            target.write(&self.gpu.queue, &plane.samples, 1);
        }
    }

    fn spatial_guess(
        &mut self,
        woven: &WgpuImage,
        parity: usize,
        kind: PlaneKind,
        target: &mut WgpuImage,
    ) {
        let kernel = match kind {
            PlaneKind::Luma => Kernel::GuessLuma,
            PlaneKind::Chroma => Kernel::GuessChroma,
        };
        self.run(kernel, &[woven], &parity_of(parity), &[target]);
    }

    fn deinterlace(
        &mut self,
        input: &FusionInput<'_, WgpuImage>,
        settings: &FusionParameters,
        target: &mut WgpuImage,
    ) {
        self.fuse_plane(Kernel::Cells, input, settings, target);
    }

    fn deinterlace_pair(
        &mut self,
        inputs: &[FusionInput<'_, WgpuImage>; 2],
        settings: &FusionParameters,
        targets: [&mut WgpuImage; 2],
    ) {
        for (input, target) in inputs.iter().zip(targets) {
            self.fuse_plane(Kernel::CellChroma, input, settings, target);
        }
    }

    fn calm_colour(
        &mut self,
        planes: [&WgpuImage; 3],
        field_step: usize,
        targets: [&mut WgpuImage; 2],
    ) {
        let values = parameters(&[[field_step as f32, 0.0, 0.0, 0.0]]);
        let [cb, cr] = targets;
        self.run(Kernel::Calm, &planes, &values, &[cb, cr]);
    }

    fn begin_steady(&mut self, chroma: [&WgpuImage; 2], accumulator: &mut WgpuImage) {
        self.run(Kernel::Begin, &chroma, &parameters(&[]), &[accumulator]);
    }

    fn accumulate_steady(
        &mut self,
        current: [&WgpuImage; 3],
        reference: &SteadyReference<'_, WgpuImage>,
        previous: &WgpuImage,
        accumulator: &mut WgpuImage,
    ) {
        let [luma, cb, cr] = current;
        let [other_luma, other_cb, other_cr] = reference.planes;
        let inputs = [
            luma,
            cb,
            cr,
            other_luma,
            other_cb,
            other_cr,
            reference.vectors,
            previous,
        ];
        let values = parameters(&[[reference.parity as f32, reference.weight, 0.0, 0.0]]);
        self.run(Kernel::Accumulate, &inputs, &values, &[accumulator]);
    }

    fn resolve_steady(&mut self, accumulator: &WgpuImage, targets: [&mut WgpuImage; 2]) {
        let dummy = self.dummy.clone();
        let [cb, cr] = targets;
        let inputs = [accumulator, &dummy];
        self.run(Kernel::Resolve, &inputs, &parameters(&[]), &[cb, cr]);
    }

    fn steady_luma(
        &mut self,
        luma: &WgpuImage,
        references: &[SteadyReference<'_, WgpuImage>],
        settings: &SteadyLumaParameters,
        target: &mut WgpuImage,
    ) {
        let dummy = self.dummy.clone();
        let count = references.len().min(REFERENCES);
        let mut values = parameters(&[[
            count as f32,
            settings.patch_sigma,
            settings.point_sigma,
            settings.block_sigma,
        ]]);
        let mut inputs = [&dummy; 1 + 2 * REFERENCES];
        inputs[0] = luma;
        for (slot, item) in references.iter().take(count).enumerate() {
            inputs[1 + slot] = item.planes[0];
            inputs[1 + REFERENCES + slot] = item.vectors;
            values[1 + slot][0] = item.weight;
        }
        self.run(Kernel::SteadyLuma, &inputs, &values, &[target]);
    }

    fn detail_residual(
        &mut self,
        estimate: &WgpuImage,
        field: &WgpuImage,
        vectors: Option<&WgpuImage>,
        settings: &ResidualParameters,
        residual: &mut WgpuImage,
    ) {
        let dummy = self.dummy.clone();
        let values = parameters(&[[
            settings.parity as f32,
            settings.factor_x,
            settings.factor_y,
            flag(vectors.is_some()),
        ]]);
        let inputs = [estimate, field, vectors.unwrap_or(&dummy)];
        self.run(Kernel::Residual, &inputs, &values, &[residual]);
    }

    fn detail_trust(&mut self, residual: &WgpuImage, trusted: &mut WgpuImage) {
        self.run(Kernel::Trust, &[residual], &parameters(&[]), &[trusted]);
    }

    fn detail_correct(
        &mut self,
        estimate: &WgpuImage,
        observations: &[DetailObservation<'_, WgpuImage>],
        factor: [f32; 2],
        target: &mut WgpuImage,
    ) {
        let dummy = self.dummy.clone();
        let count = observations.len().min(OBSERVATIONS);
        let mut values = parameters(&[[factor[0], factor[1], count as f32, 0.0]]);
        let mut inputs = [&dummy; 1 + 2 * OBSERVATIONS];
        inputs[0] = estimate;
        for (slot, item) in observations.iter().take(count).enumerate() {
            inputs[1 + slot] = item.residual;
            inputs[1 + OBSERVATIONS + slot] = item.vectors.unwrap_or(&dummy);
            values[1 + slot] = [item.parity as f32, flag(item.vectors.is_some()), 0.0, 0.0];
        }
        self.run(Kernel::Correct, &inputs, &values, &[target]);
    }

    fn detail_range(&mut self, initial: &WgpuImage, range: &mut WgpuImage) {
        let dummy = self.dummy.clone();
        let inputs = [initial, &dummy];
        self.run(Kernel::Spread, &inputs, &parameters(&[]), &[range]);
    }

    fn detail_limit(&mut self, estimate: &WgpuImage, range: &WgpuImage, target: &mut WgpuImage) {
        self.run(
            Kernel::Limit,
            &[estimate, range],
            &parameters(&[]),
            &[target],
        );
    }

    fn set_colour_table(&mut self, table: &ColourTable) {
        let bytes: Vec<u8> = table
            .values
            .iter()
            .flat_map(|&[y, cb, cr]| [y, cb, cr, 0.0])
            .flat_map(f32::to_le_bytes)
            .collect();
        if bytes.len() != self.table.width * self.table.height * 16 {
            return;
        }
        self.submit();
        self.table.write(&self.gpu.queue, &bytes, 16);
    }

    fn apply_colour(
        &mut self,
        planes: [&WgpuImage; 3],
        luma: &mut WgpuImage,
        chroma: &mut WgpuImage,
    ) {
        let table = self.table.clone();
        let [source, cb, cr] = planes;
        let values = parameters(&[[luma.width as f32, luma.height as f32, 0.0, 0.0]]);
        let inputs = [source, cb, cr, &table];
        self.run(Kernel::Colour, &inputs, &values, &[luma, chroma]);
    }

    fn resample(&mut self, source: &WgpuImage, settings: ScaleParameters, target: &mut WgpuImage) {
        let values = parameters(&[[
            settings.scale,
            settings.offset,
            flag(settings.vertical),
            0.0,
        ]]);
        self.run(Kernel::Resample, &[source], &values, &[target]);
    }

    fn warp(&mut self, source: &WgpuImage, settings: &WarpParameters, target: &mut WgpuImage) {
        let [ax, ay] = settings.column_x;
        let [bx, by] = settings.column_y;
        let [x, y] = settings.offset;
        let values = parameters(&[[ax, ay, bx, by], [x, y, flag(settings.chroma), 0.0]]);
        self.run(Kernel::Warp, &[source], &values, &[target]);
    }

    fn sharpen(&mut self, source: &WgpuImage, strength: f32, noise: f32, target: &mut WgpuImage) {
        let values = parameters(&[[strength, noise, 0.0, 0.0]]);
        self.run(Kernel::Sharpen, &[source], &values, &[target]);
    }

    fn store(
        &mut self,
        luma: &WgpuImage,
        chroma: &WgpuImage,
        ten_bit: bool,
    ) -> Result<WgpuPending, EngineError> {
        self.queue_store(luma, chroma, ten_bit)
    }

    fn read_back(
        &mut self,
        pending: WgpuPending,
    ) -> impl Future<Output = Result<StoredPlanes, EngineError>> {
        self.fetch(pending)
    }
}
