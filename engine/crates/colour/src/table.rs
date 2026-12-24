// SPDX-License-Identifier: AGPL-3.0-only

use crate::bake;
use crate::manual::ManualAdjustment;
use crate::spaces::Triple;
use crate::values::ColourValues;
use crate::vec2::Vec2;

const CELLS: usize = ColourTable::SIZE * ColourTable::SIZE * ColourTable::SIZE;

#[derive(Debug, Clone, PartialEq)]
pub struct ColourTable {
    pub values: Vec<Triple>,
}

impl ColourTable {
    pub const SIZE: usize = 33;

    pub fn identity() -> Self {
        Self {
            values: (0..CELLS).map(grid_input).collect(),
        }
    }

    pub fn bake(source: ColourValues, manual: &ManualAdjustment) -> Self {
        let effective = effective_values(source, manual);
        if effective.is_identity() {
            return Self::identity();
        }
        Self {
            values: (0..CELLS)
                .map(|cell| bake::transform(grid_input(cell), &effective))
                .collect(),
        }
    }

    pub fn entry(&self, y: usize, cb: usize, cr: usize) -> Option<Triple> {
        self.values
            .get(y + Self::SIZE * (cb + Self::SIZE * cr))
            .copied()
    }
}

fn grid_input(cell: usize) -> Triple {
    let size = ColourTable::SIZE;
    let scale = (size - 1) as f32;
    let y = cell % size;
    let cb = (cell / size) % size;
    let cr = cell / (size * size);
    [y as f32 / scale, cb as f32 / scale, cr as f32 / scale]
}

fn effective_values(source: ColourValues, manual: &ManualAdjustment) -> ColourValues {
    let amount = manual.amount.clamp(0.0, 1.5);
    let brightness = manual.brightness.clamp(-1.0, 1.0);
    let contrast = manual.contrast.clamp(-1.0, 1.0);
    let warmth = manual.warmth.clamp(-1.0, 1.0);
    let colour = manual.colour.clamp(-1.0, 1.0);
    let mut values = if manual.auto_colour {
        source.scaled(amount)
    } else {
        ColourValues::default()
    };
    values.black += brightness * 30.0;
    values.contrast += contrast * 0.25;
    values.colour = (values.colour * (1.0 + colour)).max(0.0);
    let warmth_shift = Vec2::new(warmth, -warmth) * 0.02;
    values.mid_tint = values.mid_tint + warmth_shift;
    values.shadow_tint = values.shadow_tint + warmth_shift * 0.5;
    values.highlight_tint = values.highlight_tint + warmth_shift * 0.5;
    values
}
