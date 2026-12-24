// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::VecDeque;

use super::frame::PictureBuffer;
use super::headers::{CodingType, PictureHeader, QuantiserMatrices};
use super::picture::{self, SliceData};
use super::slice::{PictureContext, Scratch};

pub(crate) struct Job<'a> {
    pub(crate) header: PictureHeader,
    pub(crate) matrices: &'a QuantiserMatrices,
    pub(crate) is_second_field: bool,
    pub(crate) macroblock_width: usize,
    pub(crate) macroblock_height: usize,
    pub(crate) slices: &'a [SliceData],
    pub(crate) data: &'a [u8],
}

#[derive(Default)]
pub(crate) struct Pool {
    buffers: Vec<PictureBuffer>,
    forward: Option<usize>,
    backward: Option<usize>,
    current: Option<usize>,
    ready: VecDeque<usize>,
}

impl Pool {
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn reset(&mut self) {
        (self.forward, self.backward, self.current) = (None, None, None);
        self.ready.clear();
    }

    pub(crate) fn has_current(&self) -> bool {
        self.current.is_some()
    }

    pub(crate) fn current_mut(&mut self) -> Option<&mut PictureBuffer> {
        self.current.and_then(|index| self.buffers.get_mut(index))
    }

    fn free_slot(&mut self) -> usize {
        let held = [self.forward, self.backward];
        let free = (0..self.buffers.len())
            .find(|index| !held.contains(&Some(*index)) && !self.ready.contains(index));
        free.unwrap_or_else(|| {
            self.buffers.push(PictureBuffer::default());
            self.buffers.len() - 1
        })
    }

    pub(crate) fn begin_bidirectional(&mut self, closed_group: bool) -> bool {
        if self.backward.is_none() || (self.forward.is_none() && !closed_group) {
            return false;
        }
        self.current = Some(self.free_slot());
        true
    }

    pub(crate) fn begin_anchor(&mut self, is_intra: bool) -> bool {
        if !is_intra && self.backward.is_none() {
            return false;
        }
        self.ready.extend(self.backward);
        self.forward = self.backward.take();
        let slot = self.free_slot();
        self.backward = Some(slot);
        self.current = Some(slot);
        true
    }

    pub(crate) fn complete(&mut self, is_bidirectional: bool) {
        let finished = self.current.take();
        if is_bidirectional {
            self.ready.extend(finished);
        }
    }

    pub(crate) fn release_backward(&mut self) {
        self.ready.extend(self.backward.take());
    }

    pub(crate) fn take_ready(&mut self) -> Option<&PictureBuffer> {
        let index = self.ready.pop_front()?;
        self.buffers.get(index)
    }

    pub(crate) fn decode(&mut self, job: Job, scratch: &mut Scratch, decoded: &mut [bool]) {
        let Some(current) = self.current.filter(|&index| index < self.buffers.len()) else {
            return;
        };
        let mut destination = std::mem::take(&mut self.buffers[current]);
        let held = |index: Option<usize>| {
            index
                .filter(|&index| index != current)
                .and_then(|i| self.buffers.get(i))
        };
        let is_bidirectional = job.header.coding_type == CodingType::Bidirectional;
        let context = PictureContext {
            header: job.header,
            matrices: job.matrices,
            forward: held(self.forward),
            backward: if is_bidirectional {
                held(self.backward)
            } else {
                None
            },
            is_second_field: job.is_second_field,
            macroblock_width: job.macroblock_width,
            macroblock_height: job.macroblock_height,
        };
        picture::decode(
            context,
            &mut destination,
            scratch,
            job.slices,
            job.data,
            decoded,
        );
        picture::conceal(context, &mut destination, decoded);
        self.buffers[current] = destination;
    }
}
