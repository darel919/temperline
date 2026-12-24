// SPDX-License-Identifier: AGPL-3.0-only

use std::future::{Future, ready};

use objc2_metal::MTLPixelFormat;
use temperline_colour::ColourTable;
use temperline_gpu::{
    Channels, DetailObservation, EngineError, FilterBackend, FusionInput, FusionParameters,
    PlaneKind, ResidualParameters, ScaleParameters, SteadyReference, StoredPlanes, WarpParameters,
};
use temperline_model::Plane;

use crate::commands::Bind::{self, Read, Write};
use crate::fusion::REFERENCES;
use crate::image::{MetalImage, Ring, Shape};
use crate::kernel::Kernel;
use crate::parameters::Parameters;
use crate::{MetalBackend, MetalPending};

const OBSERVATIONS: usize = 7;
const PIPELINE_DEPTH: usize = 4;
const LARGEST_SIDE: usize = 16384;

fn parity(value: usize) -> Parameters {
    Parameters::new().int(value as i32)
}

impl MetalBackend {
    fn stage(&mut self, shape: Shape, bytes: &[u8], target: &mut MetalImage) {
        let latest = self.commands.latest();
        let completed = self.commands.completed();
        let next = target.uploads.advance(
            &mut self.textures,
            shape,
            &target.texture,
            latest,
            completed,
        );
        match next {
            Ok(next) if next.write(bytes) => target.texture = next,
            _ => self.commands.fail(),
        }
    }
}

impl FilterBackend for MetalBackend {
    type Image = MetalImage;
    type Pending = MetalPending;

    fn create_image(
        &mut self,
        width: usize,
        height: usize,
        channels: Channels,
    ) -> Result<MetalImage, EngineError> {
        let fits = |side| (1..=LARGEST_SIDE).contains(&side);
        if !fits(width) || !fits(height) {
            return Err(EngineError::AllocationFailed);
        }
        let format = match channels {
            Channels::One => MTLPixelFormat::R16Float,
            Channels::Two => MTLPixelFormat::RG16Float,
            Channels::Four => MTLPixelFormat::RGBA16Float,
        };
        Ok(MetalImage {
            texture: self.textures.create(Shape::flat(format, width, height))?,
            uploads: Ring::default(),
        })
    }

    fn pipeline_depth(&self) -> usize {
        PIPELINE_DEPTH
    }

    fn submit(&mut self) {
        self.commands.submit();
    }

    fn upload(&mut self, plane: &Plane, target: &mut MetalImage) {
        let shape = Shape::flat(MTLPixelFormat::R8Unorm, target.width(), target.height());
        self.stage(shape.shared(), &plane.samples, target);
    }

    fn spatial_guess(
        &mut self,
        woven: &MetalImage,
        field: usize,
        kind: PlaneKind,
        target: &mut MetalImage,
    ) {
        let kernel = match kind {
            PlaneKind::Luma => Kernel::GuessLuma,
            PlaneKind::Chroma => Kernel::GuessChroma,
        };
        let binds = [Read(&woven.texture), Write(&target.texture)];
        self.dispatch(kernel, &binds, parity(field), &target.texture);
    }

    fn write_vectors(&mut self, vectors: &[[f32; 4]], target: &mut MetalImage) {
        let shape = Shape::flat(MTLPixelFormat::RGBA32Float, target.width(), target.height());
        let bytes = vectors.as_flattened();
        // SAFETY: any `f32` slice may be viewed as its bytes, four per value, for the same lifetime.
        let bytes =
            unsafe { std::slice::from_raw_parts(bytes.as_ptr().cast::<u8>(), size_of_val(bytes)) };
        self.stage(shape.shared(), bytes, target);
    }

    fn deinterlace(
        &mut self,
        input: &FusionInput<'_, MetalImage>,
        settings: &FusionParameters,
        target: &mut MetalImage,
    ) {
        self.fuse_cells(input, settings, target);
    }

    fn deinterlace_pair(
        &mut self,
        inputs: &[FusionInput<'_, MetalImage>; 2],
        settings: &FusionParameters,
        targets: [&mut MetalImage; 2],
    ) {
        self.fuse_chroma(inputs, settings, targets);
    }

    fn calm_colour(
        &mut self,
        planes: [&MetalImage; 3],
        field_step: usize,
        targets: [&mut MetalImage; 2],
    ) {
        let [luma, cb, cr] = planes;
        let [calm_cb, calm_cr] = targets;
        let binds = [
            Read(&luma.texture),
            Read(&cb.texture),
            Read(&cr.texture),
            Write(&calm_cb.texture),
            Write(&calm_cr.texture),
        ];
        self.dispatch(Kernel::Calm, &binds, parity(field_step), &calm_cb.texture);
    }

    fn steady(
        &mut self,
        current: [&MetalImage; 3],
        references: &[SteadyReference<'_, MetalImage>],
        _accumulators: &mut [MetalImage; 2],
        targets: [&mut MetalImage; 2],
    ) {
        let references = &references[..references.len().min(REFERENCES)];
        let values = Parameters::new()
            .int(references.len() as i32)
            .ints::<REFERENCES>(references.iter().map(|item| item.parity as i32))
            .slots::<REFERENCES>(references.iter().map(|item| item.weight));
        let [steady_cb, steady_cr] = targets;
        let dummy = self.dummy.clone();
        let mut binds = [Read(&dummy); 5 + 4 * REFERENCES];
        for (slot, plane) in current.iter().enumerate() {
            binds[slot] = Read(&plane.texture);
        }
        binds[3] = Write(&steady_cb.texture);
        binds[4] = Write(&steady_cr.texture);
        for (plane, own) in current.iter().enumerate() {
            for slot in 0..REFERENCES {
                let image = references.get(slot).map_or(*own, |item| item.planes[plane]);
                binds[5 + plane * REFERENCES + slot] = Read(&image.texture);
            }
        }
        for (slot, item) in references.iter().enumerate() {
            binds[5 + 3 * REFERENCES + slot] = Read(&item.vectors.texture);
        }
        self.dispatch(Kernel::Steady, &binds, values, &steady_cb.texture);
    }

    fn detail_residual(
        &mut self,
        estimate: &MetalImage,
        field: &MetalImage,
        vectors: Option<&MetalImage>,
        settings: &ResidualParameters,
        residual: &mut MetalImage,
    ) {
        let values = parity(settings.parity)
            .int(i32::from(vectors.is_some()))
            .floats(&[settings.factor_x, settings.factor_y]);
        let dummy = self.dummy.clone();
        let binds = [
            Read(&estimate.texture),
            Read(&field.texture),
            Read(vectors.map_or(&dummy, |vectors| &vectors.texture)),
            Write(&residual.texture),
        ];
        self.dispatch(Kernel::Residual, &binds, values, &residual.texture);
    }

    fn detail_trust(&mut self, residual: &MetalImage, trusted: &mut MetalImage) {
        let binds = [Read(&residual.texture), Write(&trusted.texture)];
        self.dispatch(Kernel::Trust, &binds, Parameters::new(), &trusted.texture);
    }

    fn detail_correct(
        &mut self,
        estimate: &MetalImage,
        observations: &[DetailObservation<'_, MetalImage>],
        factor: [f32; 2],
        target: &mut MetalImage,
    ) {
        let observations = &observations[..observations.len().min(OBSERVATIONS)];
        let values = Parameters::new()
            .int(observations.len() as i32)
            .ints::<OBSERVATIONS>(observations.iter().map(|item| item.parity as i32))
            .floats(&factor);
        let dummy = self.dummy.clone();
        let mut binds: [Bind<'_>; 2 + OBSERVATIONS + REFERENCES] =
            [Read(&dummy); 2 + OBSERVATIONS + REFERENCES];
        binds[0] = Read(&estimate.texture);
        binds[1] = Write(&target.texture);
        for (slot, item) in observations.iter().enumerate() {
            binds[2 + slot] = Read(&item.residual.texture);
        }
        let moving = observations.iter().filter_map(|item| item.vectors);
        for (slot, vectors) in moving.take(REFERENCES).enumerate() {
            binds[2 + OBSERVATIONS + slot] = Read(&vectors.texture);
        }
        self.dispatch(Kernel::Correct, &binds, values, &target.texture);
    }

    fn detail_range(&mut self, initial: &MetalImage, range: &mut MetalImage) {
        let binds = [Read(&initial.texture), Write(&range.texture)];
        self.dispatch(Kernel::Range, &binds, Parameters::new(), &range.texture);
    }

    fn detail_limit(&mut self, estimate: &MetalImage, range: &MetalImage, target: &mut MetalImage) {
        let binds = [
            Read(&estimate.texture),
            Read(&range.texture),
            Write(&target.texture),
        ];
        self.dispatch(Kernel::Limit, &binds, Parameters::new(), &target.texture);
    }

    fn set_colour_table(&mut self, table: &ColourTable) {
        self.replace_table(table);
    }

    fn apply_colour(
        &mut self,
        planes: [&MetalImage; 3],
        luma: &mut MetalImage,
        chroma: &mut MetalImage,
    ) {
        let [source, cb, cr] = planes;
        let table = self.table.clone();
        let binds = [
            Read(&source.texture),
            Read(&cb.texture),
            Read(&cr.texture),
            Read(&table),
            Write(&luma.texture),
            Write(&chroma.texture),
        ];
        self.dispatch(Kernel::Colour, &binds, Parameters::new(), &luma.texture);
    }

    fn resample(
        &mut self,
        source: &MetalImage,
        settings: ScaleParameters,
        target: &mut MetalImage,
    ) {
        self.scale_plane(source, settings, target);
    }

    fn warp(&mut self, source: &MetalImage, settings: &WarpParameters, target: &mut MetalImage) {
        let values = Parameters::new()
            .floats(&settings.column_x)
            .floats(&settings.column_y)
            .floats(&settings.offset)
            .int(i32::from(settings.chroma))
            .int(0);
        let binds = [Read(&source.texture), Write(&target.texture)];
        self.dispatch(Kernel::Warp, &binds, values, &target.texture);
    }

    fn sharpen(&mut self, source: &MetalImage, strength: f32, noise: f32, target: &mut MetalImage) {
        let binds = [Read(&source.texture), Write(&target.texture)];
        let values = Parameters::new().floats(&[strength, noise]);
        self.dispatch(Kernel::Sharpen, &binds, values, &target.texture);
    }

    fn store(
        &mut self,
        luma: &MetalImage,
        chroma: &MetalImage,
        ten_bit: bool,
    ) -> Result<MetalPending, EngineError> {
        self.queue_store(&luma.texture, &chroma.texture, ten_bit)
    }

    fn read_back(
        &mut self,
        pending: MetalPending,
    ) -> impl Future<Output = Result<StoredPlanes, EngineError>> {
        ready(self.fetch(pending))
    }
}
