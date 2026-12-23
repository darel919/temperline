// SPDX-License-Identifier: AGPL-3.0-only

use super::headers::CodingType;
use super::idct;
use super::macroblock_tables::{
    BACKWARD, CODED_BLOCK_PATTERN, FORWARD, INTRA, PATTERN, QUANT, TYPE_B, TYPE_I, TYPE_P,
};
use super::slice::{Corrupt, MotionVector, SliceDecoder};

impl SliceDecoder<'_, '_> {
    pub(crate) fn decode_macroblock(&mut self) -> Result<(), Corrupt> {
        self.read_modes()?;
        let is_intra = self.macroblock.kind & INTRA != 0;
        if is_intra {
            if self.context.header.concealment_motion_vectors {
                self.read_motion_vectors(0)?;
                self.reader.skip(1);
            } else {
                self.reset_motion_predictors();
            }
        } else {
            self.reset_dc_predictors();
            self.read_non_intra_motion()?;
            self.predict()?;
        }
        self.decode_residual(is_intra)?;
        self.store_macroblock();
        Ok(())
    }

    fn read_modes(&mut self) -> Result<(), Corrupt> {
        let table = match self.context.header.coding_type {
            CodingType::Intra => &*TYPE_I,
            CodingType::Predicted => &*TYPE_P,
            CodingType::Bidirectional => &*TYPE_B,
        };
        let kind = table.decode(&mut self.reader).ok_or(Corrupt)?;
        self.macroblock.kind = kind;
        let moves = kind & (FORWARD | BACKWARD) != 0;
        let is_field = self.context.is_field();
        let frame_only = self.context.header.frame_prediction_frame_dct;
        self.macroblock.motion_type = if is_field { 1 } else { 2 };
        if moves && (is_field || !frame_only) {
            self.macroblock.motion_type = self.reader.read(2);
            if self.macroblock.motion_type == 0 {
                return Err(Corrupt);
            }
        }
        self.macroblock.field_dct = false;
        if !is_field && !frame_only && kind & (INTRA | PATTERN) != 0 {
            self.macroblock.field_dct = self.reader.flag();
        }
        if kind & QUANT != 0 {
            self.read_quantiser_scale();
        }
        Ok(())
    }

    fn read_non_intra_motion(&mut self) -> Result<(), Corrupt> {
        if self.macroblock.kind & FORWARD != 0 {
            self.read_motion_vectors(0)?;
        }
        if self.macroblock.kind & BACKWARD != 0 {
            self.read_motion_vectors(1)?;
        }
        if self.context.header.coding_type == CodingType::Predicted
            && self.macroblock.kind & FORWARD == 0
        {
            self.reset_motion_predictors();
            self.macroblock.kind |= FORWARD;
            self.macroblock.motion_type = if self.context.is_field() { 1 } else { 2 };
            self.macroblock.vectors[0] = MotionVector::default();
            self.macroblock.field_select[0] = self.context.parity();
        }
        Ok(())
    }

    fn decode_residual(&mut self, is_intra: bool) -> Result<(), Corrupt> {
        let mut pattern = if is_intra { 63 } else { 0 };
        if self.macroblock.kind & PATTERN != 0 {
            pattern = CODED_BLOCK_PATTERN
                .decode(&mut self.reader)
                .ok_or(Corrupt)?;
        }
        for index in 0..6_u32 {
            if pattern & (32 >> index) == 0 {
                continue;
            }
            let row_mask = if is_intra {
                self.decode_intra_block(index.saturating_sub(3) as usize)?
            } else {
                self.decode_non_intra_block()?
            };
            idct::transform(
                &self.scratch.coefficients,
                row_mask,
                &mut self.scratch.residual,
            );
            self.merge_block(index, is_intra);
        }
        Ok(())
    }
}
