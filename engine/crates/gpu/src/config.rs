// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::{Raster, ScanType};

use crate::EngineError;

const LARGEST_SIDE: usize = 8192;
const SMALLEST_SIDE: usize = 16;
const REMASTER_SHARPENING: f32 = 1.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DetailLevel {
    #[default]
    Off,
    Natural,
    Crisp,
}

impl DetailLevel {
    fn strength(self) -> f32 {
        match self {
            Self::Off => 0.0,
            Self::Natural => 0.55,
            Self::Crisp => 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EngineConfiguration {
    pub source: Raster,
    pub output: Raster,
    pub scan: ScanType,
    pub ten_bit: bool,
    pub detail: DetailLevel,
    pub draft: bool,
    pub remaster: bool,
}

impl EngineConfiguration {
    pub(crate) fn validate(&self) -> Result<(), EngineError> {
        let fits = |raster: Raster| {
            [raster.width, raster.height]
                .iter()
                .all(|side| side % 2 == 0 && (SMALLEST_SIDE..=LARGEST_SIDE).contains(side))
        };
        if fits(self.source) && fits(self.output) {
            Ok(())
        } else {
            Err(EngineError::UnsupportedConfiguration)
        }
    }

    pub(crate) fn recovers_detail(&self) -> bool {
        self.remaster && !self.draft && self.scan != ScanType::Progressive
    }

    pub(crate) fn sharpening(&self) -> f32 {
        let share = if self.recovers_detail() {
            REMASTER_SHARPENING
        } else {
            1.0
        };
        self.detail.strength() * share
    }

    pub(crate) fn detail_raster(&self) -> Raster {
        if !self.recovers_detail() {
            return self.source;
        }
        let clamped = |output: usize, source: usize| output.max(source).min(source * 2);
        Raster::new(
            clamped(self.output.width, self.source.width),
            clamped(self.output.height, self.source.height),
        )
    }
}
