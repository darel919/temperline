// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::Arc;

use temperline_model::ByteSource;

const CHUNK: usize = 1 << 20;

pub(crate) struct Window {
    source: Arc<dyn ByteSource>,
    start: u64,
    bytes: Vec<u8>,
}

impl Window {
    pub(crate) fn new(source: Arc<dyn ByteSource>) -> Self {
        Self {
            source,
            start: 0,
            bytes: Vec::new(),
        }
    }

    pub(crate) fn len(&self) -> u64 {
        self.source.len()
    }

    pub(crate) fn view(&mut self, offset: u64, count: usize) -> &[u8] {
        let end = offset.saturating_add(count as u64).min(self.len());
        let held = self.start + self.bytes.len() as u64;
        if offset < self.start || end > held {
            self.load(offset, count.max(CHUNK));
        }
        let from = usize::try_from(offset.saturating_sub(self.start))
            .unwrap_or(usize::MAX)
            .min(self.bytes.len());
        let to = from.saturating_add(count).min(self.bytes.len());
        &self.bytes[from..to]
    }

    fn load(&mut self, offset: u64, count: usize) {
        let remaining = self.len().saturating_sub(offset);
        let count = usize::try_from(remaining).map_or(count, |rest| rest.min(count));
        self.bytes.resize(count, 0);
        self.start = offset;
        let mut filled = 0;
        while filled < count {
            let read = self
                .source
                .read_at(offset + filled as u64, &mut self.bytes[filled..]);
            if read == 0 {
                break;
            }
            filled += read;
        }
        self.bytes.truncate(filled);
    }
}
