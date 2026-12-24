// SPDX-License-Identifier: AGPL-3.0-only

use super::simd::{B8, B16, Bytes};

#[derive(Debug, Clone, Copy)]
pub(crate) struct Source<'a> {
    pub(crate) samples: &'a [u8],
    pub(crate) stride: usize,
}

pub(crate) struct Target<'a> {
    pub(crate) samples: &'a mut [u8],
    pub(crate) stride: usize,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Block {
    pub(crate) rows: usize,
    pub(crate) right: bool,
    pub(crate) down: bool,
    pub(crate) average: bool,
}

#[inline]
unsafe fn kernel<V: Bytes, const RIGHT: bool, const DOWN: bool>(
    mut target: *mut u8,
    target_stride: usize,
    mut source: *const u8,
    source_stride: usize,
    block: Block,
) {
    for row in 0..block.rows {
        if row > 0 {
            // SAFETY: the caller checked that every row below lies inside both buffers.
            unsafe {
                target = target.add(target_stride);
                source = source.add(source_stride);
            }
        }
        // SAFETY: the caller checked LANES bytes, plus one to the right and one row down when used.
        unsafe {
            let a = V::load(source);
            let mut value = match (RIGHT, DOWN) {
                (false, false) => a,
                (true, false) => a.average(V::load(source.add(1))),
                (false, true) => a.average(V::load(source.add(source_stride))),
                (true, true) => V::average_of_four(
                    a,
                    V::load(source.add(1)),
                    V::load(source.add(source_stride)),
                    V::load(source.add(source_stride + 1)),
                ),
            };
            if block.average {
                value = value.average(V::load(target));
            }
            value.store(target);
        }
    }
}

fn run<V: Bytes>(target: Target, source: Source, block: Block) {
    let Some(last) = block.rows.checked_sub(1) else {
        return;
    };
    let read =
        source.stride * (last + usize::from(block.down)) + V::LANES + usize::from(block.right);
    let written = target.stride * last + V::LANES;
    if read > source.samples.len() || written > target.samples.len() {
        return;
    }
    let (to, from) = (target.samples.as_mut_ptr(), source.samples.as_ptr());
    // SAFETY: the lengths checked above cover every access the kernel makes for this block.
    unsafe {
        match (block.right, block.down) {
            (false, false) => {
                kernel::<V, false, false>(to, target.stride, from, source.stride, block)
            }
            (true, false) => {
                kernel::<V, true, false>(to, target.stride, from, source.stride, block)
            }
            (false, true) => {
                kernel::<V, false, true>(to, target.stride, from, source.stride, block)
            }
            (true, true) => kernel::<V, true, true>(to, target.stride, from, source.stride, block),
        }
    }
}

pub(crate) fn predict<const WIDTH: usize>(target: Target, source: Source, block: Block) {
    if WIDTH == 16 {
        run::<B16>(target, source, block);
    } else {
        run::<B8>(target, source, block);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::simd::scalar;

    #[test]
    fn simd_matches_scalar() {
        let source: Vec<u8> = (0..40 * 40)
            .map(|i: u32| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
            .collect();
        for bits in 0..8 {
            let block = Block {
                rows: 16,
                right: bits & 1 != 0,
                down: bits & 2 != 0,
                average: bits & 4 != 0,
            };
            let (mut fast, mut slow) = (vec![77u8; 16 * 16], vec![77u8; 16 * 16]);
            let from = Source {
                samples: &source,
                stride: 40,
            };
            run::<B16>(
                Target {
                    samples: &mut fast,
                    stride: 16,
                },
                from,
                block,
            );
            run::<scalar::B16>(
                Target {
                    samples: &mut slow,
                    stride: 16,
                },
                from,
                block,
            );
            assert_eq!(fast, slow);
            run::<B8>(
                Target {
                    samples: &mut fast,
                    stride: 16,
                },
                from,
                block,
            );
            run::<scalar::B8>(
                Target {
                    samples: &mut slow,
                    stride: 16,
                },
                from,
                block,
            );
            assert_eq!(fast, slow);
        }
    }
}
