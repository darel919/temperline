// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::Plane;

const CELL: usize = 16;
const THRESHOLD: f64 = 26.0;

#[derive(Default)]
pub(crate) struct SceneCutGate {
    recent: Vec<Vec<f64>>,
}

impl SceneCutGate {
    pub fn is_cut(&mut self, luma: &Plane, parity: usize) -> bool {
        let current = thumbnail(luma, parity);
        let cut =
            self.recent.len() == 2 && self.recent.iter().all(|earlier| differs(earlier, &current));
        if self.recent.len() == 2 {
            self.recent.remove(0);
        }
        self.recent.push(current);
        cut
    }
}

fn differs(first: &[f64], second: &[f64]) -> bool {
    if first.len() != second.len() || first.is_empty() {
        return false;
    }
    let sum: f64 = first.iter().zip(second).map(|(a, b)| (a - b).abs()).sum();
    sum / first.len() as f64 > THRESHOLD
}

fn thumbnail(luma: &Plane, parity: usize) -> Vec<f64> {
    let (columns, rows) = (luma.width / CELL, luma.height / CELL);
    let mut result = vec![0.0; columns * rows];
    for (index, mean) in result.iter_mut().enumerate() {
        let (row, column) = (index / columns, index % columns);
        let total: u32 = (row * CELL + parity..(row + 1) * CELL)
            .step_by(2)
            .flat_map(|y| {
                let start = y * luma.width + column * CELL;
                luma.samples
                    .get(start..start + CELL)
                    .unwrap_or_default()
                    .iter()
                    .step_by(2)
            })
            .map(|&sample| u32::from(sample))
            .sum();
        *mean = f64::from(total) / (CELL * CELL / 4) as f64;
    }
    result
}
