// SPDX-License-Identifier: AGPL-3.0-only

use std::future::Future;

use temperline_colour::ColourTable;
use temperline_model::Plane;

use crate::EngineError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channels {
    One,
    Two,
    Four,
}

impl Channels {
    pub fn count(self) -> usize {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Four => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaneKind {
    Luma,
    Chroma,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchMode {
    Coarsest,
    Descend,
    Refine,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SearchParameters {
    pub mode: SearchMode,
    pub integer_steps: u32,
    pub fractional_steps: u32,
    pub penalty: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FusionParameters {
    pub parity: usize,
    pub plane_scale: f32,
    pub block_sigma: f32,
    pub local_sigma: f32,
    pub spatial_weight: f32,
}

pub struct FusionReference<'a, I> {
    pub plane: &'a I,
    pub vectors: &'a I,
    pub parity: usize,
    pub distance: i32,
    pub weight: f32,
}

pub struct SteadyReference<'a, I> {
    pub planes: [&'a I; 3],
    pub vectors: &'a I,
    pub parity: usize,
    pub weight: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResidualParameters {
    pub parity: usize,
    pub factor_x: f32,
    pub factor_y: f32,
}

pub struct DetailObservation<'a, I> {
    pub residual: &'a I,
    pub vectors: Option<&'a I>,
    pub parity: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScaleParameters {
    pub scale: f32,
    pub offset: f32,
    pub vertical: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarpParameters {
    pub column_x: [f32; 2],
    pub column_y: [f32; 2],
    pub offset: [f32; 2],
    pub chroma: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredPlanes {
    pub luma: Vec<u8>,
    pub chroma: Vec<u8>,
}

pub trait FilterBackend {
    type Image;
    type Pending;

    fn create_image(
        &mut self,
        width: usize,
        height: usize,
        channels: Channels,
    ) -> Result<Self::Image, EngineError>;

    fn pipeline_depth(&self) -> usize {
        0
    }

    fn submit(&mut self) {}

    fn upload(&mut self, plane: &Plane, target: &mut Self::Image);

    fn spatial_guess(
        &mut self,
        woven: &Self::Image,
        parity: usize,
        kind: PlaneKind,
        target: &mut Self::Image,
    );

    fn smooth_vertical(&mut self, source: &Self::Image, target: &mut Self::Image);

    fn downsample(&mut self, source: &Self::Image, target: &mut Self::Image);

    fn search_motion(
        &mut self,
        current: &Self::Image,
        reference: &Self::Image,
        seeds: Option<&Self::Image>,
        parameters: &SearchParameters,
        vectors: &mut Self::Image,
    );

    fn fuse(
        &mut self,
        guess: &Self::Image,
        references: &[FusionReference<'_, Self::Image>],
        parameters: &FusionParameters,
        target: &mut Self::Image,
    );

    fn comb_check(
        &mut self,
        fused: &Self::Image,
        guess: &Self::Image,
        parity: usize,
        threshold: f32,
        target: &mut Self::Image,
    );

    fn calm_colour(
        &mut self,
        planes: [&Self::Image; 3],
        field_step: usize,
        targets: [&mut Self::Image; 2],
    );

    fn steady(
        &mut self,
        current: [&Self::Image; 3],
        references: &[SteadyReference<'_, Self::Image>],
        accumulators: &mut [Self::Image; 2],
        targets: [&mut Self::Image; 2],
    ) {
        let [_, cb, cr] = current;
        let [first, second] = accumulators;
        let (mut previous, mut next) = (first, second);
        self.begin_steady([cb, cr], previous);
        for reference in references {
            self.accumulate_steady(current, reference, previous, next);
            std::mem::swap(&mut previous, &mut next);
        }
        self.resolve_steady(previous, targets);
    }

    fn begin_steady(&mut self, _chroma: [&Self::Image; 2], _accumulator: &mut Self::Image) {}

    fn accumulate_steady(
        &mut self,
        _current: [&Self::Image; 3],
        _reference: &SteadyReference<'_, Self::Image>,
        _previous: &Self::Image,
        _accumulator: &mut Self::Image,
    ) {
    }

    fn resolve_steady(&mut self, _accumulator: &Self::Image, _targets: [&mut Self::Image; 2]) {}

    fn detail_residual(
        &mut self,
        estimate: &Self::Image,
        field: &Self::Image,
        vectors: Option<&Self::Image>,
        parameters: &ResidualParameters,
        residual: &mut Self::Image,
    );

    fn detail_trust(&mut self, residual: &Self::Image, trusted: &mut Self::Image);

    fn detail_correct(
        &mut self,
        estimate: &Self::Image,
        observations: &[DetailObservation<'_, Self::Image>],
        factor: [f32; 2],
        target: &mut Self::Image,
    );

    fn detail_range(&mut self, initial: &Self::Image, range: &mut Self::Image);

    fn detail_limit(
        &mut self,
        estimate: &Self::Image,
        range: &Self::Image,
        target: &mut Self::Image,
    );

    fn set_colour_table(&mut self, table: &ColourTable);

    fn apply_colour(
        &mut self,
        planes: [&Self::Image; 3],
        luma: &mut Self::Image,
        chroma: &mut Self::Image,
    );

    fn resample(
        &mut self,
        source: &Self::Image,
        parameters: ScaleParameters,
        target: &mut Self::Image,
    );

    fn warp(&mut self, source: &Self::Image, parameters: &WarpParameters, target: &mut Self::Image);

    fn sharpen(
        &mut self,
        source: &Self::Image,
        strength: f32,
        noise: f32,
        target: &mut Self::Image,
    );

    fn store(
        &mut self,
        luma: &Self::Image,
        chroma: &Self::Image,
        ten_bit: bool,
    ) -> Result<Self::Pending, EngineError>;

    fn read_back(
        &mut self,
        pending: Self::Pending,
    ) -> impl Future<Output = Result<StoredPlanes, EngineError>>;
}
