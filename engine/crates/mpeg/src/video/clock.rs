// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::{Rational, VideoFrame};

use super::decoder::DecodedFrame;
use crate::demux::TICKS_PER_SECOND;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Clock {
    origin: Option<i64>,
    last: Option<i64>,
}

impl Clock {
    pub(crate) fn new(origin: Option<i64>) -> Self {
        Self { origin, last: None }
    }

    pub(crate) fn stamp(
        &mut self,
        decoded: DecodedFrame,
        frame_rate: Option<Rational>,
    ) -> VideoFrame {
        let rate = frame_rate.unwrap_or(Rational::integer(25));
        let step = TICKS_PER_SECOND.saturating_mul(rate.denominator()) / rate.numerator().max(1);
        let predicted = self.last.map(|last| last.saturating_add(step));
        let mut ticks = predicted.or(decoded.pts).unwrap_or(0);
        if let (Some(pts), Some(predicted)) = (decoded.pts, predicted)
            && pts > predicted.saturating_add(step / 2)
        {
            ticks = pts;
        }
        self.last = Some(ticks);
        let origin = *self.origin.get_or_insert(ticks);
        let mut frame = decoded.frame;
        frame.presentation_time = Rational::new(ticks.saturating_sub(origin), TICKS_PER_SECOND);
        frame
    }
}
