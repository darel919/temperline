// SPDX-License-Identifier: AGPL-3.0-only

use super::frame::{LUMA, PictureBuffer, View};
use super::headers::CodingType;
use super::macroblock_tables::{BACKWARD, FORWARD};
use super::motion::{self, Block, Target};
use super::slice::{Corrupt, MotionVector, SliceDecoder};

#[derive(Clone, Copy)]
struct Request {
    direction: usize,
    source_field: Option<usize>,
    destination_field: Option<usize>,
    vector: MotionVector,
    row_offset: usize,
    rows: usize,
    average: bool,
}

struct Placement {
    x: usize,
    y: usize,
    width: usize,
    height: usize,
}

struct Sampling {
    offset: usize,
    right: bool,
    down: bool,
}

fn sample(view: View, placement: &Placement, vector: MotionVector) -> Option<Sampling> {
    let limit_x = view.width.checked_sub(placement.width)? as i64 * 2;
    let limit_y = view.height.checked_sub(placement.height)? as i64 * 2;
    let half_x = (placement.x as i64 * 2 + i64::from(vector.x)).clamp(0, limit_x) as usize;
    let half_y = (placement.y as i64 * 2 + i64::from(vector.y)).clamp(0, limit_y) as usize;
    Some(Sampling {
        offset: view.offset + (half_y >> 1) * view.stride + (half_x >> 1),
        right: half_x & 1 != 0,
        down: half_y & 1 != 0,
    })
}

impl SliceDecoder<'_, '_> {
    pub(crate) fn predict(&mut self) -> Result<(), Corrupt> {
        if self.macroblock.motion_type == 3 {
            return self.predict_dual_prime();
        }
        let mut average = false;
        for (direction, flag) in [FORWARD, BACKWARD].into_iter().enumerate() {
            if self.macroblock.kind & flag != 0 {
                self.predict_direction(direction, average)?;
                average = true;
            }
        }
        Ok(())
    }

    fn predict_direction(&mut self, direction: usize, average: bool) -> Result<(), Corrupt> {
        let state = self.macroblock;
        let frame_motion = Request {
            direction,
            source_field: None,
            destination_field: None,
            vector: state.vectors[direction],
            row_offset: 0,
            rows: 16,
            average,
        };
        if !self.context.is_field() && state.motion_type != 1 {
            return self.run(frame_motion);
        }
        let parts = if self.context.is_field() && state.motion_type != 2 {
            1
        } else {
            2
        };
        for part in 0..parts {
            let slot = part * 2 + direction;
            let (destination, row_offset) = if self.context.is_field() {
                (self.context.parity(), part * 8)
            } else {
                (part, 0)
            };
            self.run(Request {
                source_field: Some(state.field_select[slot]),
                destination_field: Some(destination),
                vector: state.vectors[slot],
                row_offset,
                rows: if self.context.is_field() {
                    16 / parts
                } else {
                    8
                },
                ..frame_motion
            })?;
        }
        Ok(())
    }

    fn predict_dual_prime(&mut self) -> Result<(), Corrupt> {
        let vector = self.macroblock.vectors[0];
        let delta = self.macroblock.dual_prime;
        let is_field = self.context.is_field();
        let targets = if is_field {
            self.context.parity()..self.context.parity() + 1
        } else {
            0..2
        };
        for target in targets {
            let rows = if is_field { 16 } else { 8 };
            let distance = match is_field {
                true => 1,
                false if (target == 0) == self.context.header.top_field_first => 1,
                false => 3,
            };
            let scaled = |value: i32| (value.saturating_mul(distance) + i32::from(value > 0)) >> 1;
            let mut opposite = MotionVector {
                x: scaled(vector.x) + delta.x,
                y: scaled(vector.y) + delta.y,
            };
            opposite.y += if target == 0 { -1 } else { 1 };
            for (source, vector, average) in [(target, vector, false), (1 - target, opposite, true)]
            {
                self.run(Request {
                    direction: 0,
                    source_field: Some(source),
                    destination_field: Some(target),
                    vector,
                    row_offset: 0,
                    rows,
                    average,
                })?;
            }
        }
        Ok(())
    }

    fn run(&mut self, request: Request) -> Result<(), Corrupt> {
        let parity = request.source_field.unwrap_or(0);
        let own_field = self.context.header.coding_type == CodingType::Predicted
            && self.context.is_second_field
            && parity != self.context.parity();
        let reference: &PictureBuffer = match request.direction {
            1 => self.context.backward.ok_or(Corrupt)?,
            _ if own_field => self.destination,
            _ => self.context.forward.ok_or(Corrupt)?,
        };
        let is_field = self.context.is_field();
        for plane in 0..3 {
            let samples = match plane {
                LUMA => &mut self.scratch.luma[..],
                _ => &mut self.scratch.chroma[plane - 1][..],
            };
            predict_plane(
                samples,
                reference,
                plane,
                (self.column, self.row),
                is_field,
                &request,
            );
        }
        Ok(())
    }
}

fn predict_plane(
    samples: &mut [u8],
    reference: &PictureBuffer,
    plane: usize,
    (column, row): (usize, usize),
    is_field: bool,
    request: &Request,
) {
    let scale = if plane == LUMA { 1 } else { 2 };
    let size = 16 / scale;
    let interleaved = request.destination_field.filter(|_| !is_field);
    let step = if interleaved.is_some() {
        size / 2
    } else {
        size
    };
    let placement = Placement {
        x: column * size,
        y: row * step + request.row_offset / scale,
        width: size,
        height: request.rows / scale,
    };
    let vector = if plane == LUMA {
        request.vector
    } else {
        request.vector.chroma()
    };
    let view = reference.view(plane, request.source_field);
    let Some(sampling) = sample(view, &placement, vector) else {
        return;
    };
    let first_row = interleaved.unwrap_or(0) + request.row_offset / scale;
    let stride = if interleaved.is_some() {
        size * 2
    } else {
        size
    };
    let target = Target {
        samples: samples.get_mut(first_row * size..).unwrap_or_default(),
        stride,
    };
    let source = reference.source(plane, sampling.offset, view.stride);
    let block = Block {
        rows: placement.height,
        right: sampling.right,
        down: sampling.down,
        average: request.average,
    };
    if plane == LUMA {
        motion::predict::<16>(target, source, block);
    } else {
        motion::predict::<8>(target, source, block);
    }
}
