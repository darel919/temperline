// SPDX-License-Identifier: AGPL-3.0-only

@group(0) @binding(0) var first: texture_2d<f32>;
@group(0) @binding(1) var bounds: texture_2d<f32>;

const OVERSHOOT: f32 = 0.1;

@fragment
fn spread(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(position.xy);
    var low = 1.0;
    var high = 0.0;
    for (var column = -2; column <= 2; column++) {
        let value = load(first, at + vec2<i32>(column, 0)).r;
        low = min(low, value);
        high = max(high, value);
    }
    return truncated(vec4<f32>(low, high, 0.0, 0.0));
}

@fragment
fn limit(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(position.xy);
    var low = 1.0;
    var high = 0.0;
    for (var row = -2; row <= 2; row++) {
        let found = load(bounds, at + vec2<i32>(0, row));
        low = min(low, found.r);
        high = max(high, found.g);
    }
    let slack = (high - low) * OVERSHOOT;
    let known = load(first, at).r;
    return truncated(vec4<f32>(min(max(known, low - slack), high + slack)));
}
