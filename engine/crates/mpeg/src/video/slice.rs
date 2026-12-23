// SPDX-License-Identifier: AGPL-3.0-only

use super::bits::BitReader;
use super::frame::PictureBuffer;
use super::headers::{CodingType, PictureHeader, QuantiserMatrices};
use super::macroblock_tables::{ADDRESS_INCREMENT, BACKWARD, ESCAPE_INCREMENT, FORWARD};
use super::quant::NON_LINEAR_SCALE;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Corrupt;

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct MotionVector {
    pub(crate) x: i32,
    pub(crate) y: i32,
}

impl MotionVector {
    pub(crate) fn chroma(self) -> Self {
        Self {
            x: self.x / 2,
            y: self.y / 2,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct MacroblockState {
    pub(crate) kind: u32,
    pub(crate) motion_type: u32,
    pub(crate) field_dct: bool,
    pub(crate) vectors: [MotionVector; 4],
    pub(crate) field_select: [usize; 4],
    pub(crate) dual_prime: MotionVector,
}

pub(crate) struct Scratch {
    pub(crate) luma: [u8; 256],
    pub(crate) chroma: [[u8; 64]; 2],
    pub(crate) coefficients: [i32; 64],
    pub(crate) residual: [i16; 64],
}

impl Default for Scratch {
    fn default() -> Self {
        Self {
            luma: [0; 256],
            chroma: [[0; 64]; 2],
            coefficients: [0; 64],
            residual: [0; 64],
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct PictureContext<'a> {
    pub(crate) header: PictureHeader,
    pub(crate) matrices: &'a QuantiserMatrices,
    pub(crate) forward: Option<&'a PictureBuffer>,
    pub(crate) backward: Option<&'a PictureBuffer>,
    pub(crate) is_second_field: bool,
    pub(crate) macroblock_width: usize,
    pub(crate) macroblock_height: usize,
}

impl PictureContext<'_> {
    pub(crate) fn is_field(&self) -> bool {
        self.header.structure.is_field()
    }

    pub(crate) fn parity(&self) -> usize {
        self.header.structure.parity()
    }

    pub(crate) fn rows(&self) -> usize {
        if self.is_field() {
            self.macroblock_height / 2
        } else {
            self.macroblock_height
        }
    }

    pub(crate) fn decoded_index(&self, address: usize) -> usize {
        address + self.parity() * self.rows() * self.macroblock_width
    }
}

pub(crate) struct SliceDecoder<'s, 'a> {
    pub(crate) context: PictureContext<'a>,
    pub(crate) destination: &'s mut PictureBuffer,
    pub(crate) scratch: &'s mut Scratch,
    pub(crate) reader: BitReader<'s>,
    pub(crate) quantiser_scale: i32,
    pub(crate) dc_predictors: [i32; 3],
    pub(crate) predictors: [MotionVector; 4],
    pub(crate) macroblock: MacroblockState,
    pub(crate) column: usize,
    pub(crate) row: usize,
}

impl<'s, 'a> SliceDecoder<'s, 'a> {
    pub(crate) fn new(
        context: PictureContext<'a>,
        destination: &'s mut PictureBuffer,
        scratch: &'s mut Scratch,
        bytes: &'s [u8],
        row: usize,
    ) -> Self {
        let mut decoder = Self {
            context,
            destination,
            scratch,
            reader: BitReader::new(bytes),
            quantiser_scale: 2,
            dc_predictors: [0; 3],
            predictors: [MotionVector::default(); 4],
            macroblock: MacroblockState::default(),
            column: 0,
            row,
        };
        decoder.reset_dc_predictors();
        decoder
    }

    pub(crate) fn reset_dc_predictors(&mut self) {
        self.dc_predictors = [1 << (self.context.header.intra_dc_precision + 7); 3];
    }

    pub(crate) fn reset_motion_predictors(&mut self) {
        self.predictors = [MotionVector::default(); 4];
    }

    pub(crate) fn read_quantiser_scale(&mut self) {
        let code = self.reader.read(5);
        self.quantiser_scale = if self.context.header.non_linear_quantiser {
            NON_LINEAR_SCALE[(code & 31) as usize]
        } else {
            code as i32 * 2
        };
    }

    pub(crate) fn decode(&mut self, decoded: &mut [bool]) -> Result<(), Corrupt> {
        self.read_quantiser_scale();
        while self.reader.flag() {
            self.reader.read(8);
            if self.reader.is_exhausted() {
                return Err(Corrupt);
            }
        }
        let width = self.context.macroblock_width;
        let end = (self.row + 1) * width;
        let mut next = self.row * width;
        let mut first = true;
        loop {
            let address = next + self.address_increment()? - 1;
            if address >= end {
                return Err(Corrupt);
            }
            if !first {
                for skipped in next..address {
                    self.skip_macroblock(skipped, decoded)?;
                }
            }
            self.column = address - self.row * width;
            self.decode_macroblock()?;
            self.mark(address, decoded);
            next = address + 1;
            first = false;
            if self.reader.peek(23) == 0 || self.reader.is_exhausted() {
                return Ok(());
            }
        }
    }

    fn mark(&self, address: usize, decoded: &mut [bool]) {
        if let Some(slot) = decoded.get_mut(self.context.decoded_index(address)) {
            *slot = true;
        }
    }

    fn address_increment(&mut self) -> Result<usize, Corrupt> {
        let table = &*ADDRESS_INCREMENT;
        let mut total = 0;
        loop {
            let value = table.decode(&mut self.reader).ok_or(Corrupt)?;
            if value != ESCAPE_INCREMENT {
                return Ok(total + value as usize);
            }
            total += 33;
            if total > self.context.macroblock_width * self.context.macroblock_height {
                return Err(Corrupt);
            }
        }
    }

    fn skip_macroblock(&mut self, address: usize, decoded: &mut [bool]) -> Result<(), Corrupt> {
        self.column = address - self.row * self.context.macroblock_width;
        self.reset_dc_predictors();
        self.macroblock.motion_type = if self.context.is_field() { 1 } else { 2 };
        self.macroblock.field_select[0] = self.context.parity();
        self.macroblock.field_select[1] = self.context.parity();
        match self.context.header.coding_type {
            CodingType::Intra => return Err(Corrupt),
            CodingType::Predicted => {
                self.reset_motion_predictors();
                self.macroblock.kind = FORWARD;
                self.macroblock.vectors[0] = MotionVector::default();
            }
            CodingType::Bidirectional => {
                self.macroblock.kind &= FORWARD | BACKWARD;
                if self.macroblock.kind == 0 {
                    return Err(Corrupt);
                }
                self.macroblock.vectors[0] = self.predictors[0];
                self.macroblock.vectors[1] = self.predictors[1];
            }
        }
        self.predict()?;
        self.store_macroblock();
        self.mark(address, decoded);
        Ok(())
    }
}
