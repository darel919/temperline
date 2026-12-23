// SPDX-License-Identifier: AGPL-3.0-only

const WINDOW: f64 = 0.25;

pub(super) fn weights(support: &[f32], rate: f64) -> Vec<f32> {
    let reach = (WINDOW * rate).round() as usize;
    let mut totals = Vec::with_capacity(support.len() + 1);
    totals.push(0.0_f32);
    for &value in support {
        let previous = totals[totals.len() - 1];
        totals.push(previous + ramp(value, 0.35, 0.6));
    }
    (0..support.len())
        .map(|index| {
            let low = index.saturating_sub(reach);
            let high = (index + reach + 1).min(support.len());
            ramp((totals[high] - totals[low]) / (high - low) as f32, 0.3, 0.7)
        })
        .collect()
}

fn ramp(value: f32, low: f32, high: f32) -> f32 {
    let share = ((value - low) / (high - low)).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}
