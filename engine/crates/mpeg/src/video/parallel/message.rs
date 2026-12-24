// SPDX-License-Identifier: AGPL-3.0-only

use std::ops::Range;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender};

use temperline_model::{MediaError, Rational};

use crate::video::decoder::DecodedFrame;
use crate::video::stream::Unit;

#[derive(Default)]
pub(super) struct Batch {
    data: Vec<u8>,
    units: Vec<(u8, Range<usize>, Option<i64>)>,
}

impl Batch {
    pub(super) fn push(&mut self, unit: &Unit) {
        let start = self.data.len();
        self.data.extend_from_slice(unit.body);
        self.units
            .push((unit.code, start..self.data.len(), unit.pts));
    }

    pub(super) fn units(&self) -> impl Iterator<Item = Unit<'_>> {
        self.units.iter().map(|(code, range, pts)| Unit {
            code: *code,
            body: self.data.get(range.clone()).unwrap_or_default(),
            pts: *pts,
        })
    }

    pub(super) fn is_empty(&self) -> bool {
        self.units.is_empty()
    }

    pub(super) fn size(&self) -> (usize, usize) {
        (self.data.len(), self.units.len())
    }
}

pub(super) enum Input {
    Units(Arc<Batch>),
    EndOfChunk,
    EndOfStream,
    Abandon,
}

pub(super) enum Output {
    Frame(DecodedFrame, Option<Rational>),
    Failed(MediaError),
    Done,
}

pub(super) struct Job {
    pub(super) input: Receiver<Input>,
    pub(super) output: SyncSender<Output>,
}
