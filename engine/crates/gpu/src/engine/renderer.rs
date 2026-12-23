// SPDX-License-Identifier: AGPL-3.0-only

use temperline_analysis::stabilisation::FrameCorrection;
use temperline_colour::ColourTable;
use temperline_model::{OutputFrame, Raster, Rational};

use crate::{
    Channels, DetailLevel, EngineConfiguration, EngineError, FilterBackend, ScaleParameters,
    WarpParameters,
};

struct Graded<I> {
    size: Raster,
    luma: I,
    chroma: I,
    luma_rows: I,
    chroma_rows: I,
}

pub(crate) struct OutputRenderer<I> {
    configuration: EngineConfiguration,
    graded: Option<Graded<I>>,
    luma_scaled: I,
    luma_sharp: I,
    chroma_scaled: I,
    table: Vec<[f32; 3]>,
    pub noise: f32,
}

pub(crate) struct Queued<P> {
    pending: P,
    time: Rational,
}

impl<I> OutputRenderer<I> {
    pub fn new<B: FilterBackend<Image = I>>(
        backend: &mut B,
        configuration: EngineConfiguration,
    ) -> Result<Self, EngineError> {
        let output = configuration.output;
        let table = ColourTable::identity();
        backend.set_colour_table(&table);
        Ok(Self {
            configuration,
            graded: None,
            luma_scaled: backend.create_image(output.width, output.height, Channels::One)?,
            luma_sharp: backend.create_image(output.width, output.height, Channels::One)?,
            chroma_scaled: backend.create_image(
                output.width / 2,
                output.height / 2,
                Channels::Two,
            )?,
            table: table.values,
            noise: 0.008,
        })
    }

    pub fn set_table<B: FilterBackend<Image = I>>(&mut self, backend: &mut B, table: ColourTable) {
        if table.values != self.table {
            backend.set_colour_table(&table);
            self.table = table.values;
        }
    }

    pub fn render<B: FilterBackend<Image = I>>(
        &mut self,
        backend: &mut B,
        planes: [&I; 3],
        size: Raster,
        correction: Option<FrameCorrection>,
        time: Rational,
    ) -> Result<Queued<B::Pending>, EngineError> {
        let graded = match self.graded.take().filter(|graded| graded.size == size) {
            Some(graded) => graded,
            None => Graded::new(backend, size, self.configuration.output)?,
        };
        let graded = self.graded.insert(graded);
        backend.apply_colour(planes, &mut graded.luma, &mut graded.chroma);
        let output = self.configuration.output;
        match correction {
            Some(correction) => {
                let parameters = warp_parameters(&correction, size, output);
                backend.warp(&graded.luma, &parameters, &mut self.luma_scaled);
                let chroma = WarpParameters {
                    chroma: true,
                    ..parameters
                };
                backend.warp(&graded.chroma, &chroma, &mut self.chroma_scaled);
            }
            None => scale(
                backend,
                graded,
                output,
                &mut self.luma_scaled,
                &mut self.chroma_scaled,
            ),
        }
        let mut luma = &self.luma_scaled;
        if self.configuration.detail != DetailLevel::Off {
            backend.sharpen(
                luma,
                self.configuration.sharpening(),
                self.noise,
                &mut self.luma_sharp,
            );
            luma = &self.luma_sharp;
        }
        let pending = backend.store(luma, &self.chroma_scaled, self.configuration.ten_bit)?;
        Ok(Queued { pending, time })
    }
}

impl<P> Queued<P> {
    pub fn time(&self) -> Rational {
        self.time
    }

    pub async fn read_back<B: FilterBackend<Pending = P>>(
        self,
        backend: &mut B,
        configuration: &EngineConfiguration,
    ) -> Result<OutputFrame, EngineError> {
        let stored = backend.read_back(self.pending).await?;
        Ok(OutputFrame {
            size: configuration.output,
            ten_bit: configuration.ten_bit,
            luma: stored.luma,
            chroma: stored.chroma,
            time: self.time,
        })
    }
}

impl<I> Graded<I> {
    fn new<B: FilterBackend<Image = I>>(
        backend: &mut B,
        size: Raster,
        output: Raster,
    ) -> Result<Self, EngineError> {
        Ok(Self {
            size,
            luma: backend.create_image(size.width, size.height, Channels::One)?,
            chroma: backend.create_image(size.width, size.height, Channels::Two)?,
            luma_rows: backend.create_image(output.width, size.height, Channels::One)?,
            chroma_rows: backend.create_image(output.width / 2, size.height, Channels::Two)?,
        })
    }
}

fn scale<B: FilterBackend>(
    backend: &mut B,
    graded: &mut Graded<B::Image>,
    output: Raster,
    luma: &mut B::Image,
    chroma: &mut B::Image,
) {
    let horizontal = graded.size.width as f32 / output.width as f32;
    let vertical = graded.size.height as f32 / output.height as f32;
    let pass = |scale, offset, vertical| ScaleParameters {
        scale,
        offset,
        vertical,
    };
    backend.resample(
        &graded.luma,
        pass(horizontal, 0.0, false),
        &mut graded.luma_rows,
    );
    backend.resample(&graded.luma_rows, pass(vertical, 0.0, true), luma);
    let shifted = pass(horizontal * 2.0, -0.5 * horizontal, false);
    backend.resample(&graded.chroma, shifted, &mut graded.chroma_rows);
    backend.resample(&graded.chroma_rows, pass(vertical * 2.0, 0.0, true), chroma);
}

fn warp_parameters(correction: &FrameCorrection, size: Raster, output: Raster) -> WarpParameters {
    let target = [output.width as f32, output.height as f32];
    let ratio = [
        size.width as f32 / target[0],
        size.height as f32 / target[1],
    ];
    let (sine, cosine) = correction.angle.sin_cos();
    let (rotate_x, rotate_y) = ([cosine, -sine], [sine, cosine]);
    let centre = [target[0] / 2.0, target[1] / 2.0];
    let shift = [correction.x, correction.y];
    let origin: [f32; 2] =
        std::array::from_fn(|i| centre[i] / correction.zoom + shift[i] * target[i]);
    let column = |rotate: [f32; 2]| std::array::from_fn(|i| rotate[i] * ratio[i] / correction.zoom);
    WarpParameters {
        column_x: column(rotate_x),
        column_y: column(rotate_y),
        offset: std::array::from_fn(|i| {
            (centre[i] - (rotate_x[i] * origin[0] + rotate_y[i] * origin[1])) * ratio[i]
        }),
        chroma: false,
    }
}
