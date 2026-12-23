// SPDX-License-Identifier: AGPL-3.0-only

use super::macroblock_tables::MOTION_MAGNITUDE;
use super::slice::{Corrupt, MotionVector, SliceDecoder};

impl SliceDecoder<'_, '_> {
    fn is_dual_prime(&self) -> bool {
        self.macroblock.motion_type == 3
    }

    pub(crate) fn read_motion_vectors(&mut self, direction: usize) -> Result<(), Corrupt> {
        let field_picture = self.context.is_field();
        let motion_type = self.macroblock.motion_type;
        let count = if motion_type == if field_picture { 2 } else { 1 } {
            2
        } else {
            1
        };
        let field_format = field_picture || motion_type != 2;
        let scaled = field_format && !field_picture;
        if count == 1 {
            if field_format && !self.is_dual_prime() {
                self.macroblock.field_select[direction] = self.reader.read(1) as usize;
            }
            self.read_vector(direction, direction, scaled)?;
            self.predictors[2 + direction] = self.predictors[direction];
        } else {
            for index in 0..2 {
                self.macroblock.field_select[index * 2 + direction] = self.reader.read(1) as usize;
                self.read_vector(index * 2 + direction, direction, scaled)?;
            }
        }
        Ok(())
    }

    fn read_vector(&mut self, slot: usize, direction: usize, scaled: bool) -> Result<(), Corrupt> {
        let [horizontal, vertical] = self.context.header.f_code[direction];
        let x = self.read_component(self.predictors[slot].x, horizontal)?;
        if self.is_dual_prime() {
            self.macroblock.dual_prime.x = self.read_dual_prime_delta();
        }
        let predicted = self.predictors[slot].y >> i32::from(scaled);
        let y = self.read_component(predicted, vertical)?;
        if self.is_dual_prime() {
            self.macroblock.dual_prime.y = self.read_dual_prime_delta();
        }
        self.macroblock.vectors[slot] = MotionVector { x, y };
        self.predictors[slot] = MotionVector {
            x,
            y: y << i32::from(scaled),
        };
        Ok(())
    }

    fn read_component(&mut self, prediction: i32, f_code: u32) -> Result<i32, Corrupt> {
        let magnitude = MOTION_MAGNITUDE.decode(&mut self.reader).ok_or(Corrupt)? as i32;
        if magnitude == 0 {
            return Ok(prediction);
        }
        if !(1..=9).contains(&f_code) {
            return Err(Corrupt);
        }
        let negative = self.reader.flag();
        let size = f_code - 1;
        let mut delta = ((magnitude - 1) << size) + self.reader.read(size) as i32 + 1;
        if negative {
            delta = -delta;
        }
        let range = 32 << size;
        let mut value = prediction.saturating_add(delta);
        if value < -(range / 2) {
            value = value.saturating_add(range);
        }
        if value >= range / 2 {
            value -= range;
        }
        Ok(value)
    }

    fn read_dual_prime_delta(&mut self) -> i32 {
        if !self.reader.flag() {
            return 0;
        }
        if self.reader.flag() { -1 } else { 1 }
    }
}
