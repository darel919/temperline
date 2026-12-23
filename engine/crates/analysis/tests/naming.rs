// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::HashSet;

use temperline_analysis::unique_file_name;

fn taken(names: &[&str]) -> HashSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn the_first_name_has_no_number() {
    let existing = taken(&[]);
    let name = unique_file_name("M2U00001.MPG", "mp4", |candidate| {
        existing.contains(candidate)
    });
    assert_eq!(name, "M2U00001.mp4");
}

#[test]
fn existing_names_move_to_2_3_and_so_on_never_overwriting() {
    let mut existing = taken(&["holiday.mp4"]);
    let name = unique_file_name("holiday.MPG", "mp4", |candidate| {
        existing.contains(candidate)
    });
    assert_eq!(name, "holiday 2.mp4");

    existing.insert("holiday 2.mp4".to_owned());
    let name = unique_file_name("holiday.MPG", "mp4", |candidate| {
        existing.contains(candidate)
    });
    assert_eq!(name, "holiday 3.mp4");

    existing.insert("holiday 3.mp4".to_owned());
    let name = unique_file_name("holiday.MPG", "mp4", |candidate| {
        existing.contains(candidate)
    });
    assert_eq!(name, "holiday 4.mp4");
    assert!(!existing.contains(&name));
}

#[test]
fn a_leading_dot_in_the_extension_is_accepted() {
    let existing = taken(&[]);
    let name = unique_file_name("clip.MPG", ".mov", |candidate| existing.contains(candidate));
    assert_eq!(name, "clip.mov");
}
