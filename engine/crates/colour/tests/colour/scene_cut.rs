// SPDX-License-Identifier: AGPL-3.0-only

use temperline_colour::SceneCutDetector;

use super::support::uniform;

#[test]
fn finds_a_cut_between_black_and_white() {
    let frames: Vec<_> = (0..10)
        .map(|index| uniform(if index < 5 { 16 } else { 235 }, index))
        .collect();
    assert_eq!(
        SceneCutDetector::shots(&frames, SceneCutDetector::DEFAULT_THRESHOLD),
        vec![0..5, 5..10]
    );
}

#[test]
fn steady_footage_is_one_shot() {
    let frames: Vec<_> = (0..8)
        .map(|index| uniform(100 + index as u8, index))
        .collect();
    assert_eq!(
        SceneCutDetector::shots(&frames, SceneCutDetector::DEFAULT_THRESHOLD),
        vec![0..8]
    );
}

#[test]
fn empty_input_has_no_shots() {
    assert!(SceneCutDetector::shots(&[], SceneCutDetector::DEFAULT_THRESHOLD).is_empty());
}

#[test]
fn cuts_at_every_change_when_threshold_is_zero() {
    let frames = [uniform(16, 0), uniform(128, 1), uniform(235, 2)];
    assert_eq!(SceneCutDetector::shots(&frames, 0.0).len(), 3);
}
