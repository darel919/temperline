// SPDX-License-Identifier: AGPL-3.0-only

use super::frame::LUMA;
use super::simd::{B8, Residual};
use super::slice::SliceDecoder;

impl SliceDecoder<'_, '_> {
    pub(crate) fn merge_block(&mut self, index: u32, is_intra: bool) {
        let index = index as usize;
        let (samples, offset, stride): (&mut [u8], usize, usize) = if index < 4 {
            let field = usize::from(self.macroblock.field_dct);
            let line = (index >> 1) * if field == 1 { 1 } else { 8 };
            (
                &mut self.scratch.luma,
                line * 16 + (index & 1) * 8,
                16 << field,
            )
        } else {
            (&mut self.scratch.chroma[(index - 4) & 1], 0, 8)
        };
        for (line, residual) in self.scratch.residual.as_chunks::<8>().0.iter().enumerate() {
            let start = offset + line * stride;
            let Some(row) = samples
                .get_mut(start..)
                .and_then(<[u8]>::first_chunk_mut::<8>)
            else {
                return;
            };
            *row = if is_intra {
                B8::from_residual(residual)
            } else {
                B8::add_residual(row, residual)
            };
        }
    }

    pub(crate) fn store_macroblock(&mut self) {
        let field = self.context.is_field().then(|| self.context.parity());
        for plane in 0..3 {
            let size = if plane == LUMA { 16 } else { 8 };
            let view = self.destination.view(plane, field);
            let samples: &[u8] = match plane {
                LUMA => &self.scratch.luma,
                _ => &self.scratch.chroma[plane - 1],
            };
            let origin = view.offset + self.row * size * view.stride + self.column * size;
            let Some(target) = self.destination.planes[plane].get_mut(origin..) else {
                continue;
            };
            if plane == LUMA {
                copy_rows::<16>(target, view.stride, samples);
            } else {
                copy_rows::<8>(target, view.stride, samples);
            }
        }
    }
}

#[inline]
fn copy_rows<const WIDTH: usize>(target: &mut [u8], stride: usize, source: &[u8]) {
    for (row, line) in source.as_chunks::<WIDTH>().0.iter().enumerate() {
        if let Some(out) = target
            .get_mut(row * stride..)
            .and_then(<[u8]>::first_chunk_mut::<WIDTH>)
        {
            *out = *line;
        }
    }
}
