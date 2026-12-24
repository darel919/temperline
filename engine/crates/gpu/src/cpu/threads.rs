// SPDX-License-Identifier: AGPL-3.0-only

use super::pool::{self, Shared};

const INLINE_LIMIT: usize = 8192;
const CHUNKS_PER_WORKER: usize = 8;

struct Split {
    rows: usize,
    share: usize,
}

impl Split {
    fn new(rows: usize, samples: usize) -> Self {
        let chunks = if samples <= INLINE_LIMIT {
            1
        } else {
            pool::parallelism() * CHUNKS_PER_WORKER
        };
        Self {
            rows,
            share: rows.div_ceil(chunks).max(1),
        }
    }

    fn run(&self, work: impl Fn(std::ops::Range<usize>) + Sync) {
        pool::run(self.rows.div_ceil(self.share), &|index| {
            let first = index * self.share;
            work(first..(first + self.share).min(self.rows));
        });
    }
}

pub(super) fn for_rows<T: Send>(data: &mut [T], row: usize, work: impl Fn(usize, &mut [T]) + Sync) {
    let row = row.max(1);
    let split = Split::new(data.len() / row, data.len());
    let shared = Shared::new(data);
    split.run(|lines| {
        for y in lines {
            // SAFETY: `y < data.len() / row` and every row is visited by exactly one chunk.
            work(y, unsafe { shared.chunk(y * row, row) });
        }
    });
}

pub(super) fn for_row_pairs<T: Send>(
    (first, first_row): (&mut [T], usize),
    (second, second_row): (&mut [T], usize),
    work: impl Fn(usize, &mut [T], &mut [T]) + Sync,
) {
    let (first_row, second_row) = (first_row.max(1), second_row.max(1));
    let rows = (first.len() / first_row).min(second.len() / second_row);
    let split = Split::new(rows, first.len());
    let (first, second) = (Shared::new(first), Shared::new(second));
    split.run(|lines| {
        for y in lines {
            // SAFETY: `y < rows`, which fits both slices, and every row is visited by exactly one chunk.
            let pair = unsafe {
                (
                    first.chunk(y * first_row, first_row),
                    second.chunk(y * second_row, second_row),
                )
            };
            work(y, pair.0, pair.1);
        }
    });
}
