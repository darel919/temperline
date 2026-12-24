// SPDX-License-Identifier: AGPL-3.0-only

use super::grain::grain;
use super::pyramid::{LEVELS, Level, PADDING, Pyramid};
use super::sad::{self, Block, COLUMNS, ROWS};

const SPACING: usize = 8;
const APRON: i32 = 4;
const FULL_SCALE: f32 = 255.0 * (COLUMNS * ROWS) as f32;
const PENALTY: f32 = 0.0004 * FULL_SCALE;
const COARSEST_STEPS: usize = 4;
const MIDDLE_STEPS: usize = 2;
const FINEST_STEPS: usize = 1;
const FRACTIONS: f32 = 8.0;
const AROUND: [[i32; 2]; 5] = [[0, 0], [-1, 0], [1, 0], [0, -1], [0, 1]];

type Vector = [i32; 2];

pub(crate) struct Vectors {
    pub whole: Vec<[f32; 4]>,
    pub fitted: Vec<[f32; 4]>,
    pub grain: f32,
}

#[derive(Clone, Copy, Default)]
struct Match {
    vector: Vector,
    difference: u32,
}

struct Grid {
    columns: usize,
    rows: usize,
    matches: Vec<Match>,
}

impl Grid {
    fn coarse(&self, column: usize, row: usize, [dx, dy]: Vector) -> Vector {
        let x = (column as i32 / 2 + dx).clamp(0, self.columns as i32 - 1) as usize;
        let y = (row as i32 / 2 + dy).clamp(0, self.rows as i32 - 1) as usize;
        self.matches[y * self.columns + x]
            .vector
            .map(|value| value * 2)
    }
}

struct Probe<'a> {
    block: Block,
    reference: &'a Level,
    origin: Vector,
    predicted: Vector,
    best: Match,
    cost: f32,
}

impl<'a> Probe<'a> {
    fn new(current: &Level, reference: &'a Level, column: usize, row: usize) -> Self {
        let origin = [column, row].map(|cell| (cell * SPACING) as i32 - APRON);
        let block = sad::load(
            &current.data[current.offset(origin[0], origin[1])..],
            current.pitch,
        );
        let mut probe = Self {
            block,
            reference,
            origin,
            predicted: [0; 2],
            best: Match::default(),
            cost: 0.0,
        };
        probe.best.difference = probe.difference([0; 2]);
        probe.cost = probe.best.difference as f32;
        probe
    }

    fn difference(&self, [x, y]: Vector) -> u32 {
        let reference = self.reference;
        let low = 1 - PADDING as i32;
        let limit = |size: usize| size as i32 + PADDING as i32 - COLUMNS as i32 - 1;
        let x = (self.origin[0] + x).clamp(low, limit(reference.width));
        let y = (self.origin[1] + y).clamp(low, limit(reference.height));
        sad::difference(
            &self.block,
            &reference.data[reference.offset(x, y)..],
            reference.pitch,
        )
    }

    fn consider(&mut self, vector: Vector) -> u32 {
        let difference = self.difference(vector);
        let away = [0, 1].map(|axis| (vector[axis] - self.predicted[axis]) as f32);
        let cost = difference as f32 + PENALTY * (away[0] * away[0] + away[1] * away[1]).sqrt();
        if cost < self.cost {
            self.cost = cost;
            self.best = Match { vector, difference };
        }
        difference
    }

    fn seed(&mut self, coarser: &Grid, column: usize, row: usize) {
        let seeds = AROUND.map(|offset| coarser.coarse(column, row, offset));
        self.predicted = seeds[0];
        for (index, &seed) in seeds.iter().enumerate() {
            if seed != self.best.vector && !seeds[..index].contains(&seed) {
                self.consider(seed);
            }
        }
    }

    fn walk(&mut self, steps: usize) -> [u32; 4] {
        let mut behind = self.best.vector;
        let mut ring = [0; 4];
        for _ in 0..steps {
            let centre = self.best.vector;
            for (found, [dx, dy]) in ring.iter_mut().zip(&AROUND[1..]) {
                let vector = [centre[0] + dx, centre[1] + dy];
                if vector != behind {
                    *found = self.consider(vector);
                }
            }
            behind = centre;
            if self.best.vector == centre {
                break;
            }
        }
        ring
    }

    fn fitted(&self, centre: Vector, ring: [u32; 4]) -> [f32; 2] {
        let [x, y] = self.best.vector;
        let ring = if centre == self.best.vector {
            ring
        } else {
            [[-1, 0], [1, 0], [0, -1], [0, 1]].map(|[dx, dy]| self.difference([x + dx, y + dy]))
        };
        let middle = self.best.difference as f32;
        let offset = |low: u32, high: u32| {
            let (low, high) = (low as f32, high as f32);
            let bend = low + high - 2.0 * middle;
            if bend <= 1.0 {
                return 0.0;
            }
            (((low - high) * 0.5 / bend).clamp(-0.5, 0.5) * FRACTIONS).round() / FRACTIONS
        };
        [
            x as f32 + offset(ring[0], ring[1]),
            y as f32 + offset(ring[2], ring[3]),
        ]
    }
}

fn grid(level: &Level) -> Grid {
    let columns = level.width.div_ceil(SPACING);
    let rows = level.height.div_ceil(SPACING);
    Grid {
        columns,
        rows,
        matches: vec![Match::default(); columns * rows],
    }
}

fn level(current: &Level, reference: &Level, coarser: Option<&Grid>, steps: usize) -> Grid {
    let mut found = grid(current);
    for (index, target) in found.matches.iter_mut().enumerate() {
        let (column, row) = (index % found.columns, index / found.columns);
        let mut probe = Probe::new(current, reference, column, row);
        if let Some(coarser) = coarser {
            probe.seed(coarser, column, row);
        }
        probe.walk(steps);
        *target = probe.best;
    }
    found
}

fn finest(current: &Level, reference: &Level, coarser: &Grid) -> Vectors {
    let shape = grid(current);
    let mut vectors = Vectors {
        whole: Vec::with_capacity(shape.matches.len()),
        fitted: Vec::with_capacity(shape.matches.len()),
        grain: 0.0,
    };
    for index in 0..shape.matches.len() {
        let (column, row) = (index % shape.columns, index / shape.columns);
        let mut probe = Probe::new(current, reference, column, row);
        probe.seed(coarser, column, row);
        let centre = probe.best.vector;
        let ring = probe.walk(FINEST_STEPS);
        let error = probe.best.difference as f32 / FULL_SCALE;
        let [x, y] = probe.best.vector.map(|value| value as f32);
        vectors.whole.push([x, y, error, 0.0]);
        let [x, y] = probe.fitted(centre, ring);
        vectors.fitted.push([x, y, error, 0.0]);
    }
    vectors.grain = grain(&vectors.fitted);
    vectors
}

pub(crate) fn search(current: &Pyramid, reference: &Pyramid) -> Vectors {
    let pair = |index: usize| (&current.levels[index], &reference.levels[index]);
    let (top, other) = pair(LEVELS - 1);
    let mut coarser = level(top, other, None, COARSEST_STEPS);
    for index in (1..LEVELS - 1).rev() {
        let (own, other) = pair(index);
        coarser = level(own, other, Some(&coarser), MIDDLE_STEPS);
    }
    let (own, other) = pair(0);
    finest(own, other, &coarser)
}
