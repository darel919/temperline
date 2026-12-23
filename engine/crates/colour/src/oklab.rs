// SPDX-License-Identifier: AGPL-3.0-only

use crate::spaces::Triple;

pub fn from_linear_rgb(rgb: Triple) -> Triple {
    let [r, g, b] = rgb;
    let l = cube_root(0.41222147 * r + 0.53633254 * g + 0.051445993 * b);
    let m = cube_root(0.2119035 * r + 0.6806995 * g + 0.10739696 * b);
    let s = cube_root(0.08830246 * r + 0.28171884 * g + 0.6299787 * b);
    [
        0.21045426 * l + 0.7936178 * m - 0.004072047 * s,
        1.9779985 * l - 2.4285922 * m + 0.4505937 * s,
        0.025904037 * l + 0.78277177 * m - 0.80867577 * s,
    ]
}

pub fn to_linear_rgb(lab: Triple) -> Triple {
    let [lightness, a, b] = lab;
    let l = cube(lightness + 0.39633778 * a + 0.21580376 * b);
    let m = cube(lightness - 0.105561346 * a - 0.06385417 * b);
    let s = cube(lightness - 0.08948418 * a - 1.2914855 * b);
    [
        4.0767417 * l - 3.3077116 * m + 0.23096993 * s,
        -1.268438 * l + 2.6097574 * m - 0.34131938 * s,
        -0.0041960863 * l - 0.7034186 * m + 1.7076147 * s,
    ]
}

fn cube(value: f32) -> f32 {
    value * value * value
}

fn cube_root(value: f32) -> f32 {
    if value < 0.0 {
        -(-value).powf(1.0 / 3.0)
    } else {
        value.powf(1.0 / 3.0)
    }
}
