// SPDX-License-Identifier: AGPL-3.0-only

@group(0) @binding(0) var current_luma: texture_2d<f32>;
@group(0) @binding(1) var current_cb: texture_2d<f32>;
@group(0) @binding(2) var current_cr: texture_2d<f32>;
@group(0) @binding(3) var other_luma: texture_2d<f32>;
@group(0) @binding(4) var other_cb: texture_2d<f32>;
@group(0) @binding(5) var other_cr: texture_2d<f32>;
@group(0) @binding(6) var vectors: texture_2d<f32>;
@group(0) @binding(7) var previous: texture_2d<f32>;

const MATCHED_BLOCK: f32 = 0.04;
const MATCHED_LUMA: f32 = 0.05;
const SAME_PAINT: f32 = 12.0 / 255.0;

fn corner(index: i32) -> vec2<f32> {
    return vec2<f32>(f32(index & 1), f32(index >> 1u));
}

fn around_current(at: vec2<f32>) -> vec2<f32> {
    var sum = vec2<f32>(0.0);
    for (var index = 0; index < 4; index++) {
        let position = at + corner(index) * 2.0 - 1.0;
        sum += vec2<f32>(bilinear(current_cb, position).r, bilinear(current_cr, position).r);
    }
    return sum / 4.0;
}

fn around_other(at: vec2<f32>) -> vec2<f32> {
    var sum = vec2<f32>(0.0);
    for (var index = 0; index < 4; index++) {
        let position = at + corner(index) * 2.0 - 1.0;
        sum += vec2<f32>(bilinear(other_cb, position).r, bilinear(other_cr, position).r);
    }
    return sum / 4.0;
}

fn luma_difference(at: vec2<f32>, shift: vec2<f32>) -> f32 {
    var sum = 0.0;
    for (var index = 0; index < 4; index++) {
        let position = at + corner(index) * 4.0 - 2.0;
        sum += abs(bilinear(current_luma, position).r - bilinear(other_luma, position + shift).r);
    }
    return sum / 4.0;
}

@fragment
fn accumulate(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = position.xy;
    let earlier = load(previous, vec2<i32>(at));
    let around = around_current(at);
    let motion = motion_at(vectors, at * 2.0);
    let shifted = at + motion.xy / 2.0;
    let borrowed = vec2<f32>(bilinear(other_cb, shifted).r, bilinear(other_cr, shifted).r);
    let found = around_other(shifted);
    let difference = dot(abs(found - around) + abs(borrowed - around) * 0.5, vec2<f32>(1.0));
    let paint = clamp(2.0 - difference / SAME_PAINT, 0.0, 1.0);
    if paint <= 0.0 {
        return earlier;
    }
    let block = motion.z / MATCHED_BLOCK;
    let local = luma_difference(at * 2.0, motion.xy) / MATCHED_LUMA;
    let real = 0.5 + 0.5 * realness(shifted.y - 0.5, params.v[0].x);
    let weight = paint * exp(-block * block - local * local) * real * params.v[0].y;
    return earlier + vec4<f32>(weight * borrowed, weight, 0.0);
}
