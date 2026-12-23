// SPDX-License-Identifier: AGPL-3.0-only

use std::ops::Range;

use super::frame::PictureBuffer;
use super::slice::{PictureContext, Scratch, SliceDecoder};

pub(crate) struct SliceData {
    pub(crate) row: usize,
    pub(crate) bytes: Range<usize>,
}

pub(crate) fn decode(
    context: PictureContext,
    destination: &mut PictureBuffer,
    scratch: &mut Scratch,
    slices: &[SliceData],
    data: &[u8],
    decoded: &mut [bool],
) {
    for slice in slices.iter().filter(|slice| slice.row < context.rows()) {
        let bytes = data.get(slice.bytes.clone()).unwrap_or_default();
        let mut decoder = SliceDecoder::new(context, destination, scratch, bytes, slice.row);
        if decoder.decode(decoded).is_err() {
            destination.is_damaged = true;
        }
    }
}

pub(crate) fn conceal(context: PictureContext, destination: &mut PictureBuffer, decoded: &[bool]) {
    let width = context.macroblock_width;
    for address in 0..context.rows() * width {
        if decoded.get(context.decoded_index(address)) == Some(&true) {
            continue;
        }
        destination.is_damaged = true;
        let Some(source) = context.forward.or(context.backward) else {
            continue;
        };
        conceal_macroblock(
            context,
            destination,
            source,
            address % width,
            address / width,
        );
    }
}

fn conceal_macroblock(
    context: PictureContext,
    destination: &mut PictureBuffer,
    source: &PictureBuffer,
    column: usize,
    row: usize,
) {
    let field = context.is_field().then(|| context.parity());
    for (plane, size) in [(0, 16), (1, 8), (2, 8)] {
        let to = destination.view(plane, field);
        let from = source.view(plane, field);
        for line in 0..size {
            let y = row * size + line;
            let start = from.offset + y * from.stride + column * size;
            let target = to.offset + y * to.stride + column * size;
            if let (Some(input), Some(output)) = (
                source.planes[plane].get(start..start + size),
                destination.planes[plane].get_mut(target..target + size),
            ) {
                output.copy_from_slice(input);
            }
        }
    }
}
