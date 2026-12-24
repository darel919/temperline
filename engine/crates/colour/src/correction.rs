// SPDX-License-Identifier: AGPL-3.0-only

use crate::reason::ShotReason;
use crate::values::ColourValues;

const MINIMUM_BLEND: f64 = 2.0;

#[derive(Debug, Clone, PartialEq)]
pub struct ShotCorrection {
    steps: Vec<ColourValues>,
    pub confidence: f32,
    pub reason: ShotReason,
}

impl ShotCorrection {
    pub fn new(steps: Vec<ColourValues>, confidence: f32, reason: ShotReason) -> Self {
        let steps = if steps.is_empty() {
            vec![ColourValues::default()]
        } else {
            steps
        };
        Self {
            steps,
            confidence,
            reason,
        }
    }

    pub fn neutral() -> Self {
        Self::new(vec![ColourValues::default()], 0.0, ShotReason::default())
    }

    pub fn steps(&self) -> &[ColourValues] {
        &self.steps
    }

    pub fn primary(&self) -> ColourValues {
        self.steps.first().copied().unwrap_or_default()
    }

    pub fn step_at(&self, index: usize) -> ColourValues {
        let last = self.steps.len().saturating_sub(1);
        self.steps.get(index.min(last)).copied().unwrap_or_default()
    }

    pub fn values_at(&self, time: f64, duration: f64) -> ColourValues {
        if self.steps.len() <= 1 || duration <= 0.0 {
            return self.primary();
        }
        let section = duration / self.steps.len() as f64;
        let blend = MINIMUM_BLEND.min(section);
        let mut result = self.primary();
        for (index, step) in self.steps.iter().enumerate().skip(1) {
            let lower = section * index as f64 - blend / 2.0;
            if time <= lower {
                break;
            }
            result = result.blended(step, smooth((time - lower) / blend));
        }
        result
    }
}

pub(crate) fn smooth(share: f64) -> f32 {
    let t = share.clamp(0.0, 1.0);
    (t * t * (3.0 - 2.0 * t)) as f32
}
