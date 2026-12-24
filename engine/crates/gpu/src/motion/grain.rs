// SPDX-License-Identifier: AGPL-3.0-only

const BEST_SHARE: usize = 10;

pub(super) fn grain(matches: &[[f32; 4]]) -> f32 {
    let mut errors: Vec<f32> = matches
        .iter()
        .map(|&[_, _, error, _]| error)
        .filter(|&error| error > 0.0)
        .collect();
    if errors.is_empty() {
        return 0.0;
    }
    let best = errors.len() / BEST_SHARE;
    *errors.select_nth_unstable_by(best, f32::total_cmp).1
}
