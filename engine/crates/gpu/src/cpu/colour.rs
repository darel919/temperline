// SPDX-License-Identifier: AGPL-3.0-only

use super::image::{CpuImage, clamp_index, mix};

const SIZE: usize = 33;
const STEPS: f32 = 32.0;

fn corners(f: [f32; 3]) -> (usize, usize, [f32; 3]) {
    let [x, y, z] = f;
    let (red, green, blue) = (1, SIZE, SIZE * SIZE);
    if x >= y {
        if y >= z {
            (red, red + green, [x, y, z])
        } else if x >= z {
            (red, red + blue, [x, z, y])
        } else {
            (blue, red + blue, [z, x, y])
        }
    } else if x >= z {
        (green, red + green, [y, x, z])
    } else if y >= z {
        (green, green + blue, [y, z, x])
    } else {
        (blue, green + blue, [z, y, x])
    }
}

#[inline]
fn tetrahedral(table: &[[f32; 3]], colour: [f32; 3]) -> [f32; 3] {
    let position = colour.map(|value| value.clamp(0.0, 1.0) * STEPS);
    let base = position.map(|value| (value as usize).min(SIZE - 2));
    let f = std::array::from_fn(|i| position[i] - base[i] as f32);
    let (first, second, ordered) = corners(f);
    let index = base[0] + SIZE * (base[1] + SIZE * base[2]);
    let entry = |offset: usize| table.get(index + offset).copied().unwrap_or_default();
    let (c0, c1) = (entry(0), entry(first));
    let (c2, c3) = (entry(second), entry(1 + SIZE + SIZE * SIZE));
    std::array::from_fn(|i| {
        c0[i] * (1.0 - ordered[0])
            + c1[i] * (ordered[0] - ordered[1])
            + c2[i] * (ordered[1] - ordered[2])
            + c3[i] * ordered[2]
    })
}

#[derive(Clone, Copy)]
struct Tap {
    low: usize,
    high: usize,
    fraction: f32,
}

impl Tap {
    fn new(position: f32, length: usize) -> Self {
        let origin = position - 0.5;
        let floor = origin.floor();
        Self {
            low: clamp_index(floor as isize, length),
            high: clamp_index(floor as isize + 1, length),
            fraction: origin - floor,
        }
    }

    #[inline]
    fn sample(self, upper: &[f32], lower: &[f32], down: f32) -> f32 {
        let top = mix(upper[self.low], upper[self.high], self.fraction);
        let bottom = mix(lower[self.low], lower[self.high], self.fraction);
        mix(top, bottom, down)
    }
}

pub(super) fn apply_colour(
    table: &[[f32; 3]],
    planes: [&CpuImage; 3],
    luma: &mut CpuImage,
    chroma: &mut CpuImage,
) {
    let [source_luma, cb, cr] = planes;
    let factor = [
        cb.width as f32 * 2.0 / luma.width as f32,
        cb.height as f32 * 2.0 / luma.height as f32,
    ];
    let across: Vec<_> = (0..luma.width)
        .map(|x| {
            let source = (x as f32 + 0.5) * factor[0] - 0.5;
            Tap::new(source * 0.5 + 0.5, cb.width)
        })
        .collect();
    CpuImage::render_pair(luma, chroma, |y, luma, chroma| {
        let source = (y as f32 + 0.5) * factor[1] - 0.5;
        let down = Tap::new(source * 0.5 + 0.25, cb.height);
        let rows = |plane: &'_ CpuImage| {
            let start = |row: usize| row * plane.width..(row + 1) * plane.width;
            (start(down.low), start(down.high))
        };
        let (upper, lower) = rows(cb);
        let blue = (&cb.data[upper.clone()], &cb.data[lower.clone()]);
        let red = (&cr.data[upper], &cr.data[lower]);
        let line = source_luma.clamped_row(y as isize);
        let last = line.len() - 1;
        for (x, ((value, texel), tap)) in luma
            .iter_mut()
            .zip(chroma.as_chunks_mut::<2>().0.iter_mut())
            .zip(&across)
            .enumerate()
        {
            let colour = [
                line[x.min(last)],
                tap.sample(blue.0, blue.1, down.fraction),
                tap.sample(red.0, red.1, down.fraction),
            ];
            let graded = tetrahedral(table, colour);
            *value = graded[0];
            *texel = [graded[1], graded[2]];
        }
    });
}
