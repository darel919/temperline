// SPDX-License-Identifier: AGPL-3.0-only

mod basis;

use super::simd::{F4, Floats};
use basis::BASIS;

#[inline]
fn butterfly<T: Floats>(terms: [T; 8]) -> (T, T) {
    let [a, b, c, d, e, f, g, h] = terms;
    let even = a.plus(c).plus(e.plus(g));
    let odd = b.plus(d).plus(f.plus(h));
    (even.plus(odd), even.minus(odd))
}

#[inline]
fn row_pass<T: Floats>(coefficients: &[i32; 8]) -> (T, T) {
    let terms = std::array::from_fn(|frequency| {
        T::load(&BASIS[frequency]).scaled(coefficients[frequency] as f32)
    });
    let (low, mirrored) = butterfly::<T>(terms);
    (low, mirrored.reversed())
}

#[inline(always)]
fn column_pass<const ROWS: usize, T: Floats>(
    rows: &[(T, T); 8],
    row_mask: u32,
    output: &mut [i16; 64],
) {
    let zero = T::load(&[0.0; 4]);
    for line in 0..4 {
        let term = |row: usize, side: fn(&(T, T)) -> T| {
            if row >= ROWS || row_mask & (1 << row) == 0 {
                zero
            } else {
                side(&rows[row]).scaled(BASIS[row][line])
            }
        };
        let (low, low_mirrored) =
            butterfly::<T>(std::array::from_fn(|row| term(row, |pair| pair.0)));
        let (high, high_mirrored) =
            butterfly::<T>(std::array::from_fn(|row| term(row, |pair| pair.1)));
        output[line * 8..line * 8 + 8].copy_from_slice(&T::rounded(low, high));
        let mirror = (7 - line) * 8;
        output[mirror..mirror + 8].copy_from_slice(&T::rounded(low_mirrored, high_mirrored));
    }
}

fn transform_with<T: Floats>(input: &[i32; 64], row_mask: u32, output: &mut [i16; 64]) {
    let zero = T::load(&[0.0; 4]);
    let mut rows = [(zero, zero); 8];
    for (index, coefficients) in input.as_chunks::<8>().0.iter().enumerate() {
        if row_mask & (1 << index) != 0 {
            rows[index] = row_pass(coefficients);
        }
    }
    if row_mask >> 2 == 0 {
        column_pass::<2, T>(&rows, row_mask, output);
    } else if row_mask >> 4 == 0 {
        column_pass::<4, T>(&rows, row_mask, output);
    } else {
        column_pass::<8, T>(&rows, row_mask, output);
    }
}

pub(crate) fn transform(input: &[i32; 64], row_mask: u32, output: &mut [i16; 64]) {
    if row_mask == 1 && input[1..8].iter().all(|&value| value == 0) {
        let flat = (input[0] as f32 * BASIS[0][0]) * BASIS[0][0];
        output.fill((flat.round() as i32).clamp(-256, 255) as i16);
        return;
    }
    transform_with::<F4>(input, row_mask, output);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::simd::scalar;

    #[test]
    fn simd_matches_scalar_and_reference() {
        let mut state = 0x2545_F491_4F6C_DD1Du64;
        for round in 0..4000 {
            let mut input = [0i32; 64];
            for value in input.iter_mut() {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                if state.is_multiple_of(4) || round % 50 == 1 {
                    *value = (state >> 32) as i32 % 300;
                }
            }
            let mask = (0..8)
                .filter(|&row| input[row * 8..row * 8 + 8].iter().any(|&v| v != 0))
                .fold(0, |m, r| m | 1 << r);
            let (mut fast, mut slow) = ([0i16; 64], [0i16; 64]);
            transform(&input, mask, &mut fast);
            transform_with::<scalar::F4>(&input, mask, &mut slow);
            assert_eq!(fast, slow);
            for (index, &value) in fast.iter().enumerate() {
                let exact = reference(&input, index % 8, index / 8)
                    .round()
                    .clamp(-256.0, 255.0);
                assert!((f64::from(value) - exact).abs() <= 1.0);
            }
        }
    }

    fn reference(input: &[i32; 64], x: usize, y: usize) -> f64 {
        let basis = |frequency: usize, position: usize| {
            let scale = if frequency == 0 { 0.125f64.sqrt() } else { 0.5 };
            scale
                * ((2 * position + 1) as f64 * frequency as f64 * std::f64::consts::PI / 16.0).cos()
        };
        (0..64)
            .map(|i| f64::from(input[i]) * basis(i % 8, x) * basis(i / 8, y))
            .sum()
    }
}
