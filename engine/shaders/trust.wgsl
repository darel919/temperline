// SPDX-License-Identifier: AGPL-3.0-only

@group(0) @binding(0) var residual: texture_2d<f32>;

const AGREEMENT: f32 = 8.0 / 255.0;
const OUTLIER_TOLERANCE: f32 = 2.5;

@fragment
fn trust(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(position.xy);
    let own = load(residual, at);
    let around = own.r
        + load(residual, at + vec2<i32>(-1, 0)).r
        + load(residual, at + vec2<i32>(1, 0)).r
        + load(residual, at + vec2<i32>(0, -1)).r
        + load(residual, at + vec2<i32>(0, 1)).r;
    let mismatch = around / 5.0 / AGREEMENT;
    let outlier = own.r / (AGREEMENT * OUTLIER_TOLERANCE);
    let trusted = exp(-mismatch * mismatch - outlier * outlier);
    return truncated(vec4<f32>(own.r, own.g * trusted, 0.0, 0.0));
}
