// SPDX-License-Identifier: AGPL-3.0-only

pub fn unique_file_name(
    source_name: &str,
    extension: &str,
    exists: impl Fn(&str) -> bool,
) -> String {
    let stem = stem_of(source_name);
    let extension = extension.strip_prefix('.').unwrap_or(extension);
    let first = with_extension(stem, extension);
    if !exists(&first) {
        return first;
    }
    (2_u64..)
        .map(|number| with_extension(&format!("{stem} {number}"), extension))
        .find(|candidate| !exists(candidate))
        .unwrap_or(first)
}

fn stem_of(name: &str) -> &str {
    match name.rfind('.') {
        Some(index) if index > 0 => &name[..index],
        _ => name,
    }
}

fn with_extension(stem: &str, extension: &str) -> String {
    if extension.is_empty() {
        stem.to_owned()
    } else {
        format!("{stem}.{extension}")
    }
}
