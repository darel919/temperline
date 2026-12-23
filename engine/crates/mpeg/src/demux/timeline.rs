// SPDX-License-Identifier: AGPL-3.0-only

pub const TICKS_PER_SECOND: i64 = 90_000;
const WRAP: i64 = 1 << 33;
const MAXIMUM_STEP: i64 = 3 * TICKS_PER_SECOND;
const RESUME_GAP: i64 = TICKS_PER_SECOND / 10;

#[derive(Debug, Clone, Default)]
pub struct Timeline {
    offset: i64,
    clock: Option<i64>,
}

impl Timeline {
    pub fn advance(&mut self, clock_reference: i64) {
        let mut value = clock_reference.saturating_add(self.offset);
        if let Some(previous) = self.clock {
            if value < previous - WRAP / 2 {
                self.offset = self.offset.saturating_add(WRAP);
                value = value.saturating_add(WRAP);
            }
            if value < previous - MAXIMUM_STEP || value > previous + MAXIMUM_STEP {
                self.offset = self.offset.saturating_add(previous + RESUME_GAP - value);
                value = previous + RESUME_GAP;
            }
        }
        self.clock = Some(value);
    }

    pub fn map(&self, raw: Option<i64>) -> Option<i64> {
        let value = raw?.saturating_add(self.offset);
        match self.clock {
            Some(clock) if value < clock - WRAP / 2 => Some(value.saturating_add(WRAP)),
            _ => Some(value),
        }
    }
}
