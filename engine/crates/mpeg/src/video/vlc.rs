// SPDX-License-Identifier: AGPL-3.0-only

use super::bits::BitReader;

const FIRST_BITS: u32 = 9;
const LINKED: u32 = 1 << 31;

pub(crate) struct VlcTable {
    width: u32,
    entries: Vec<u32>,
}

fn prefix_of(code: &str) -> u32 {
    code.bytes()
        .fold(0, |value, bit| value << 1 | u32::from(bit == b'1'))
}

fn fill(table: &mut [u32], offset: usize, prefix: u32, spare: u32, entry: u32) {
    let start = offset + ((prefix << spare) as usize);
    if let Some(slots) = table.get_mut(start..start + (1usize << spare)) {
        slots.fill(entry);
    }
}

impl VlcTable {
    pub(crate) fn new(codes: &[(&str, u32)]) -> Self {
        let longest = codes
            .iter()
            .map(|(code, _)| code.len() as u32)
            .max()
            .unwrap_or(1);
        let width = longest.min(FIRST_BITS);
        let mut entries = vec![0u32; 1 << width];
        let mut long: Vec<(u32, u32, u32, u32)> = Vec::new();
        for &(code, value) in codes {
            let (prefix, length) = (prefix_of(code), code.len() as u32);
            if length <= width {
                fill(&mut entries, 0, prefix, width - length, value << 8 | length);
            } else {
                long.push((prefix >> (length - width), prefix, length, value));
            }
        }
        long.sort_unstable_by_key(|&(head, ..)| head);
        for group in long.chunk_by(|a, b| a.0 == b.0) {
            let extra = group
                .iter()
                .map(|&(_, _, length, _)| length)
                .max()
                .unwrap_or(width)
                - width;
            let offset = entries.len();
            entries[group[0].0 as usize] = LINKED | (offset as u32) << 8 | extra;
            entries.resize(offset + (1 << extra), 0);
            for &(_, prefix, length, value) in group {
                let tail = prefix & ((1 << (length - width)) - 1);
                fill(
                    &mut entries,
                    offset,
                    tail,
                    width + extra - length,
                    value << 8 | length,
                );
            }
        }
        Self { width, entries }
    }

    #[inline]
    pub(crate) fn decode(&self, reader: &mut BitReader) -> Option<u32> {
        let mut entry = *self.entries.get(reader.peek(self.width) as usize)?;
        if entry & LINKED != 0 {
            let extra = entry & 0xFF;
            let tail = reader.peek(self.width + extra) & ((1 << extra) - 1);
            entry = *self
                .entries
                .get((((entry & !LINKED) >> 8) + tail) as usize)?;
        }
        let length = entry & 0xFF;
        if length == 0 {
            return None;
        }
        reader.skip(length);
        Some(entry >> 8)
    }
}
