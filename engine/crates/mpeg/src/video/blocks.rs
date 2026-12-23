// SPDX-License-Identifier: AGPL-3.0-only

use super::coefficient_tables::{END_OF_BLOCK, ESCAPE, ONE, ZERO};
use super::macroblock_tables::{DC_SIZE_CHROMA, DC_SIZE_LUMA};
use super::quant::{ALTERNATE, ZIGZAG};
use super::slice::{Corrupt, SliceDecoder};
use super::vlc::VlcTable;

struct Coefficients {
    index: usize,
    sum: i32,
    row_mask: u32,
}

impl SliceDecoder<'_, '_> {
    pub(crate) fn decode_intra_block(&mut self, component: usize) -> Result<u32, Corrupt> {
        self.scratch.coefficients = [0; 64];
        let sizes = if component == 0 {
            &*DC_SIZE_LUMA
        } else {
            &*DC_SIZE_CHROMA
        };
        let size = sizes.decode(&mut self.reader).ok_or(Corrupt)?;
        let predictor = self.dc_predictors.get_mut(component).ok_or(Corrupt)?;
        if size != 0 {
            let mut difference = self.reader.read(size) as i32;
            if difference < 1 << (size - 1) {
                difference -= (1 << size) - 1;
            }
            *predictor = (*predictor + difference).clamp(0, 2047);
        }
        let direct = *predictor << (3 - self.context.header.intra_dc_precision);
        self.scratch.coefficients[0] = direct;
        let table = if self.context.header.intra_vlc_format {
            &*ONE
        } else {
            &*ZERO
        };
        self.decode_coefficients::<true>(
            table,
            Coefficients {
                index: 1,
                sum: direct,
                row_mask: 1,
            },
        )
    }

    pub(crate) fn decode_non_intra_block(&mut self) -> Result<u32, Corrupt> {
        self.scratch.coefficients = [0; 64];
        let mut state = Coefficients {
            index: 0,
            sum: 0,
            row_mask: 0,
        };
        if self.reader.peek(1) == 1 {
            self.reader.skip(1);
            let level = if self.reader.flag() { -1 } else { 1 };
            let value = self.dequantise::<false>(level, self.context.matrices.non_intra[0]);
            self.scratch.coefficients[0] = value;
            state = Coefficients {
                index: 1,
                sum: value,
                row_mask: 1,
            };
        }
        self.decode_coefficients::<false>(&ZERO, state)
    }

    fn decode_coefficients<const INTRA: bool>(
        &mut self,
        table: &VlcTable,
        mut state: Coefficients,
    ) -> Result<u32, Corrupt> {
        let scan = if self.context.header.alternate_scan {
            &ALTERNATE
        } else {
            &ZIGZAG
        };
        let matrices = self.context.matrices;
        let matrix = if INTRA {
            &matrices.intra
        } else {
            &matrices.non_intra
        };
        loop {
            let symbol = table.decode(&mut self.reader).ok_or(Corrupt)?;
            if symbol == END_OF_BLOCK {
                break;
            }
            let (run, level) = self.run_and_level(symbol);
            state.index += run;
            if level == 0 {
                return Err(Corrupt);
            }
            let position = usize::from(*scan.get(state.index).ok_or(Corrupt)?) & 63;
            let value = self.dequantise::<INTRA>(level, matrix[position]);
            self.scratch.coefficients[position] = value;
            state.sum = state.sum.wrapping_add(value);
            state.row_mask |= 1 << (position >> 3);
            state.index += 1;
        }
        if state.sum & 1 == 0 {
            self.scratch.coefficients[63] ^= 1;
            state.row_mask |= 1 << 7;
        }
        Ok(state.row_mask)
    }

    #[inline]
    fn run_and_level(&mut self, symbol: u32) -> (usize, i32) {
        if symbol == ESCAPE {
            let run = self.reader.read(6) as usize;
            let level = self.reader.read(12) as i32;
            return (run, if level >= 2048 { level - 4096 } else { level });
        }
        let level = (symbol & 0xFF) as i32;
        let run = (symbol >> 8) as usize;
        (run, if self.reader.flag() { -level } else { level })
    }

    #[inline]
    fn dequantise<const INTRA: bool>(&self, level: i32, weight: i32) -> i32 {
        let bias = if INTRA { 0 } else { level.signum() };
        ((2 * level + bias) * weight * self.quantiser_scale / 32).clamp(-2048, 2047)
    }
}
