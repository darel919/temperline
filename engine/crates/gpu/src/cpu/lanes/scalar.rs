// SPDX-License-Identifier: AGPL-3.0-only

use std::ops::{Add, Div, Mul, Sub};

use super::super::image::clamp_index;

#[derive(Clone, Copy)]
pub struct F4([f32; 4]);

macro_rules! operator {
    ($trait:ident, $name:ident, $op:tt) => {
        impl $trait for F4 {
            type Output = Self;

            #[inline(always)]
            fn $name(self, other: Self) -> Self {
                Self(std::array::from_fn(|i| self.0[i] $op other.0[i]))
            }
        }
    };
}

operator!(Add, add, +);
operator!(Sub, sub, -);
operator!(Mul, mul, *);
operator!(Div, div, /);

impl F4 {
    pub fn new(values: [f32; 4]) -> Self {
        Self(values)
    }

    pub fn splat(value: f32) -> Self {
        Self([value; 4])
    }

    pub fn load(values: &[f32; 4]) -> Self {
        Self(*values)
    }

    pub fn store(self, values: &mut [f32; 4]) {
        *values = self.0;
    }

    pub fn array(self) -> [f32; 4] {
        self.0
    }

    fn map(self, change: impl Fn(f32) -> f32) -> Self {
        Self(self.0.map(change))
    }

    fn zip(self, other: Self, change: impl Fn(f32, f32) -> f32) -> Self {
        Self(std::array::from_fn(|i| change(self.0[i], other.0[i])))
    }

    pub fn min(self, other: Self) -> Self {
        self.zip(other, f32::min)
    }

    pub fn max(self, other: Self) -> Self {
        self.zip(other, f32::max)
    }

    pub fn abs(self) -> Self {
        self.map(f32::abs)
    }

    pub fn floor(self) -> Self {
        self.map(f32::floor)
    }

    pub fn round(self) -> Self {
        self.map(f32::round)
    }

    pub fn less(self, other: Self) -> [bool; 4] {
        std::array::from_fn(|i| self.0[i] < other.0[i])
    }

    pub fn same(self, other: Self) -> bool {
        self.0 == other.0
    }

    pub fn first(self) -> f32 {
        self.0[0]
    }

    pub fn select(mask: [bool; 4], yes: Self, no: Self) -> Self {
        Self(std::array::from_fn(|i| {
            if mask[i] { yes.0[i] } else { no.0[i] }
        }))
    }

    pub fn either(first: [bool; 4], second: [bool; 4]) -> [bool; 4] {
        std::array::from_fn(|i| first[i] || second[i])
    }

    pub fn transpose(rows: [Self; 4]) -> [Self; 4] {
        std::array::from_fn(|i| Self(std::array::from_fn(|j| rows[j].0[i])))
    }

    pub fn unzip(first: Self, second: Self) -> [Self; 2] {
        [
            Self([first.0[0], first.0[2], second.0[0], second.0[2]]),
            Self([first.0[1], first.0[3], second.0[1], second.0[3]]),
        ]
    }

    pub fn pairs(low: &[f32; 2], high: &[f32; 2]) -> Self {
        Self([low[0], low[1], high[0], high[1]])
    }

    pub fn deinterleave(values: &[f32; 16]) -> [Self; 4] {
        std::array::from_fn(|i| Self(std::array::from_fn(|j| values[j * 4 + i])))
    }

    pub fn neighbours(self, length: usize) -> [[usize; 4]; 2] {
        let index = self.0.map(|value| value.floor() as isize);
        [
            index.map(|index| clamp_index(index, length)),
            index.map(|index| clamp_index(index.saturating_add(1), length)),
        ]
    }
}
