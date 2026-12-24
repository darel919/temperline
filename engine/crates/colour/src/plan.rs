// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::Rational;

use crate::correction::{ShotCorrection, smooth};
use crate::manual::ManualAdjustment;
use crate::reason::ShotReason;
use crate::table::ColourTable;
use crate::values::ColourValues;

const SHOT_BLEND_SECONDS: f64 = 2.0;

const CAST_REASONS: ShotReason = ShotReason::REMOVED_GREEN_TINT
    .union(ShotReason::REMOVED_MAGENTA_TINT)
    .union(ShotReason::REMOVED_WARM_CAST)
    .union(ShotReason::REMOVED_COOL_CAST);

#[derive(Debug, Clone, PartialEq)]
pub struct PlannedShot {
    pub start: f64,
    pub duration: f64,
    pub correction: ShotCorrection,
    pub continuous: bool,
}

impl PlannedShot {
    fn values_at(&self, time: f64) -> ColourValues {
        self.correction
            .values_at((time - self.start).max(0.0), self.duration)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ColourPlan {
    shots: Vec<PlannedShot>,
}

impl ColourPlan {
    pub fn new(shots: Vec<PlannedShot>) -> Self {
        Self { shots }
    }

    pub fn shots(&self) -> &[PlannedShot] {
        &self.shots
    }

    pub fn values_at(&self, time: f64) -> ColourValues {
        let Some((first, rest)) = self.shots.split_first() else {
            return ColourValues::default();
        };
        let mut result = first.values_at(time);
        let mut previous_start = first.start;
        for shot in rest {
            let lower = if shot.continuous {
                (shot.start - SHOT_BLEND_SECONDS / 2.0).max(previous_start)
            } else {
                shot.start
            };
            if time < lower {
                break;
            }
            let share = if shot.continuous {
                (time - lower) / SHOT_BLEND_SECONDS
            } else {
                1.0
            };
            result = result.blended(&shot.values_at(time), smooth(share));
            previous_start = shot.start;
        }
        result
    }

    pub fn table(&self, at: Rational, manual: &ManualAdjustment) -> ColourTable {
        ColourTable::bake(self.values_at(at.seconds()), manual)
    }

    pub fn reason(&self) -> ShotReason {
        let combined = self
            .shots
            .iter()
            .fold(ShotReason::default(), |reason, shot| {
                reason.union(shot.correction.reason)
            });
        if combined.is_disjoint(CAST_REASONS) {
            combined
        } else {
            let mut result = combined;
            result.remove(ShotReason::NO_CAST_FOUND);
            result
        }
    }
}
