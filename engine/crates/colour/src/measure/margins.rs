// SPDX-License-Identifier: AGPL-3.0-only

use crate::frame_layout::{at_or_zero, plane_is_well_formed};
use temperline_model::Plane;

const DARK_LEVEL: u8 = 20;
const SAMPLE_STEP: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Margins {
    pub top: usize,
    pub bottom: usize,
    pub left: usize,
    pub right: usize,
}

impl Margins {
    pub fn detect(plane: &Plane) -> Self {
        let detected = Self::borders(plane);
        let inset = Self {
            top: plane.height / 50,
            bottom: plane.height / 50,
            left: plane.width / 50,
            right: plane.width / 50,
        };
        Self {
            top: detected.top.max(inset.top),
            bottom: detected.bottom.max(inset.bottom),
            left: detected.left.max(inset.left),
            right: detected.right.max(inset.right),
        }
    }

    fn borders(plane: &Plane) -> Self {
        if !plane_is_well_formed(plane) {
            return Self::default();
        }
        let vertical_cap = plane.height / 4;
        let horizontal_cap = plane.width / 4;
        let top = (0..vertical_cap)
            .take_while(|&row| is_dark_row(plane, row))
            .count();
        let bottom = (0..vertical_cap)
            .take_while(|&offset| is_dark_row(plane, plane.height - 1 - offset))
            .count();
        let left = (0..horizontal_cap)
            .take_while(|&column| is_dark_column(plane, column))
            .count();
        let right = (0..horizontal_cap)
            .take_while(|&offset| is_dark_column(plane, plane.width - 1 - offset))
            .count();
        Self {
            top,
            bottom,
            left,
            right,
        }
    }
}

fn is_dark_row(plane: &Plane, row: usize) -> bool {
    let values = (0..plane.width)
        .step_by(SAMPLE_STEP)
        .map(|x| at_or_zero(plane, x, row));
    is_mostly_dark(values)
}

fn is_dark_column(plane: &Plane, column: usize) -> bool {
    let values = (0..plane.height)
        .step_by(SAMPLE_STEP)
        .map(|y| at_or_zero(plane, column, y));
    is_mostly_dark(values)
}

fn is_mostly_dark(values: impl Iterator<Item = u8>) -> bool {
    let (dark, total) = values.fold((0usize, 0usize), |(dark, total), value| {
        (dark + usize::from(value < DARK_LEVEL), total + 1)
    });
    total > 0 && dark * 10 >= total * 9
}
