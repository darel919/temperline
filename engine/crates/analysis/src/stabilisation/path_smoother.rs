// SPDX-License-Identifier: AGPL-3.0-only

const ITERATIONS: usize = 200;

pub(super) struct PathSmoother {
    penalty: f64,
    pivot: Vec<f64>,
    near: Vec<f64>,
    far: Vec<f64>,
}

impl PathSmoother {
    pub(super) fn new(count: usize, radius: f64) -> Self {
        let stiffness = radius * radius * radius * radius;
        let penalty = (radius * radius).max(4.0);
        let mut pivot = vec![1.0 + penalty; count];
        let mut near = vec![0.0; count];
        let mut far = vec![0.0; count];
        for index in 0..count.saturating_sub(2) {
            pivot[index] += stiffness;
            pivot[index + 1] += 4.0 * stiffness;
            pivot[index + 2] += stiffness;
            near[index] -= 2.0 * stiffness;
            near[index + 1] -= 2.0 * stiffness;
            far[index] += stiffness;
        }
        let mut smoother = Self {
            penalty,
            pivot,
            near,
            far,
        };
        smoother.factorise();
        smoother
    }

    pub(super) fn smooth(&self, path: &[f32], within: f32) -> Vec<f32> {
        let target: Vec<f64> = path.iter().map(|&value| f64::from(value)).collect();
        let reach = f64::from(within);
        let mut held = target.clone();
        let mut excess = vec![0.0_f64; target.len()];
        let mut rhs = vec![0.0_f64; target.len()];
        for _ in 0..ITERATIONS {
            for (index, value) in rhs.iter_mut().enumerate() {
                *value = target[index] + self.penalty * (held[index] - excess[index]);
            }
            self.solve(&mut rhs);
            for (index, free) in rhs.iter().enumerate() {
                let wanted = free + excess[index];
                held[index] = wanted.max(target[index] - reach).min(target[index] + reach);
                excess[index] = wanted - held[index];
            }
        }
        held.into_iter().map(|value| value as f32).collect()
    }

    fn factorise(&mut self) {
        let count = self.pivot.len();
        for index in 0..count {
            if index > 0 {
                self.pivot[index] -=
                    self.near[index - 1] * self.near[index - 1] * self.pivot[index - 1];
            }
            if index > 1 {
                self.pivot[index] -=
                    self.far[index - 2] * self.far[index - 2] * self.pivot[index - 2];
            }
            if index + 1 < count {
                if index > 0 {
                    self.near[index] -=
                        self.far[index - 1] * self.pivot[index - 1] * self.near[index - 1];
                }
                self.near[index] /= self.pivot[index];
            }
            if index + 2 < count {
                self.far[index] /= self.pivot[index];
            }
        }
    }

    fn solve(&self, result: &mut [f64]) {
        let count = result.len();
        for index in 0..count {
            if index > 0 {
                result[index] -= self.near[index - 1] * result[index - 1];
            }
            if index > 1 {
                result[index] -= self.far[index - 2] * result[index - 2];
            }
        }
        for (value, pivot) in result.iter_mut().zip(&self.pivot) {
            *value /= pivot;
        }
        for index in (0..count).rev() {
            if index + 1 < count {
                result[index] -= self.near[index] * result[index + 1];
            }
            if index + 2 < count {
                result[index] -= self.far[index] * result[index + 2];
            }
        }
    }
}
