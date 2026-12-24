// SPDX-License-Identifier: AGPL-3.0-only

pub type Triple = [f32; 3];

pub fn ycbcr_to_rgb(value: Triple) -> Triple {
    let luma = (value[0] * 255.0 - 16.0) / 219.0;
    let blue = (value[1] * 255.0 - 128.0) / 224.0;
    let red = (value[2] * 255.0 - 128.0) / 224.0;
    [
        luma + 1.402 * red,
        luma - 0.344136 * blue - 0.714136 * red,
        luma + 1.772 * blue,
    ]
}

pub fn rgb_to_ycbcr(value: Triple) -> Triple {
    let luma = luma(value);
    let blue = (value[2] - luma) / 1.772;
    let red = (value[0] - luma) / 1.402;
    [
        (luma * 219.0 + 16.0) / 255.0,
        (blue * 224.0 + 128.0) / 255.0,
        (red * 224.0 + 128.0) / 255.0,
    ]
}

pub fn luma(rgb: Triple) -> f32 {
    0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2]
}

pub fn to_linear(value: f32) -> f32 {
    if value < 0.081 {
        value / 4.5
    } else {
        ((value + 0.099) / 1.099).powf(1.0 / 0.45)
    }
}

pub fn to_gamma(value: f32) -> f32 {
    if value < 0.018 {
        4.5 * value
    } else {
        1.099 * value.powf(0.45) - 0.099
    }
}
