// SPDX-License-Identifier: AGPL-3.0-only

@group(0) @binding(0) var first: texture_2d<f32>;
@group(0) @binding(1) var second: texture_2d<f32>;

struct Planes {
    @location(0) cb: vec4<f32>,
    @location(1) cr: vec4<f32>,
}

@fragment
fn begin(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(position.xy);
    return vec4<f32>(load(first, at).r, load(second, at).r, 1.0, 0.0);
}

@fragment
fn resolve(@builtin(position) position: vec4<f32>) -> Planes {
    let texel = load(first, vec2<i32>(position.xy));
    let result = texel.xy / texel.z;
    return Planes(truncated(vec4<f32>(result.x)), truncated(vec4<f32>(result.y)));
}
