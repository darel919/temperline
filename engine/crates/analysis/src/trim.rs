// SPDX-License-Identifier: AGPL-3.0-only

use std::ops::RangeInclusive;

use temperline_model::Rational;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TrimRange {
    pub start: Option<f64>,
    pub end: Option<f64>,
}

impl TrimRange {
    pub fn is_empty(&self) -> bool {
        self.start.is_none() && self.end.is_none()
    }

    pub fn mark_in(&mut self, time: f64) {
        self.start = Some(time.max(0.0));
        if self.end.is_some_and(|end| end <= time) {
            self.end = None;
        }
    }

    pub fn mark_out(&mut self, through: f64, period: f64) {
        self.end = Some(through.max(0.0) + period);
        if self.start.is_some_and(|start| start > through) {
            self.start = None;
        }
    }

    pub fn bounds(&self, duration: f64) -> RangeInclusive<f64> {
        let upper = self.end.unwrap_or(duration).max(0.0).min(duration);
        let lower = self.start.unwrap_or(0.0).max(0.0).min(upper);
        lower..=upper
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrimWindow {
    start: Rational,
    end: Option<Rational>,
}

impl TrimWindow {
    pub fn new(trim: Option<&TrimRange>, total: Rational, period: Rational) -> Self {
        let Some(trim) = trim.filter(|trim| !trim.is_empty()) else {
            return Self::unbounded();
        };
        let period_seconds = period.seconds();
        let count = ((total.seconds() / period_seconds).round() as i64).max(1);
        let bounds = trim.bounds(total.seconds());
        let first = ((*bounds.start() / period_seconds).round() as i64).min(count - 1);
        let last = ((*bounds.end() / period_seconds).round() as i64).max(first.saturating_add(1));
        Self {
            start: period * Rational::integer(first),
            end: (last < count).then(|| period * Rational::integer(last)),
        }
    }

    fn unbounded() -> Self {
        Self {
            start: Rational::ZERO,
            end: None,
        }
    }

    pub fn contains(&self, time: Rational) -> bool {
        if self.start > Rational::ZERO && time < self.start {
            return false;
        }
        self.end.is_none_or(|end| time < end)
    }

    pub fn is_before(&self, time: Rational, margin: Rational) -> bool {
        self.start > Rational::ZERO && time + margin < self.start
    }

    pub fn is_past(&self, time: Rational, margin: Rational) -> bool {
        self.end.is_some_and(|end| time >= end + margin)
    }
}
