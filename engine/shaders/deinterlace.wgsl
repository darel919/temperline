// SPDX-License-Identifier: AGPL-3.0-only

@group(0) @binding(0) var source: texture_2d<f32>;

const SHIFT_PENALTY: f32 = 0.018;

fn field_line(y: i32, parity: i32, height: i32) -> i32 {
    if y < 0 {
        return parity;
    }
    if y >= height {
        return height - 2 + parity;
    }
    return y;
}

struct Lines {
    above: i32,
    below: i32,
    above3: i32,
    below3: i32,
}

fn lines_at(y: i32, parity: i32) -> Lines {
    let height = i32(textureDimensions(source).y);
    return Lines(
        clamp(field_line(y - 1, parity, height), 0, height - 1),
        clamp(field_line(y + 1, parity, height), 0, height - 1),
        clamp(field_line(y - 3, parity, height), 0, height - 1),
        clamp(field_line(y + 3, parity, height), 0, height - 1),
    );
}

fn edge_directed(lines: Lines, x: i32) -> f32 {
    var above: array<f32, 11>;
    var below: array<f32, 11>;
    for (var index = 0; index < 11; index++) {
        above[index] = load(source, vec2<i32>(x + index - 5, lines.above)).r;
        below[index] = load(source, vec2<i32>(x + index - 5, lines.below)).r;
    }
    var best = 1.0e30;
    var shift = 0;
    for (var candidate = -3; candidate <= 3; candidate++) {
        var score = 0.0;
        for (var offset = -2; offset <= 2; offset++) {
            score += abs(above[5 + offset + candidate] - below[5 + offset - candidate]);
        }
        score += f32(abs(candidate)) * SHIFT_PENALTY;
        if score < best {
            best = score;
            shift = candidate;
        }
    }
    let first = above[5 + shift];
    let second = below[5 - shift];
    let far = load(source, vec2<i32>(x + 3 * shift, lines.above3)).r
        + load(source, vec2<i32>(x - 3 * shift, lines.below3)).r;
    let value = (9.0 * (first + second) - far) / 16.0;
    let low = min(min(above[5], below[5]), min(first, second));
    let high = max(max(above[5], below[5]), max(first, second));
    return min(max(value, low), high);
}

@fragment
fn guess_luma(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(position.xy);
    let parity = i32(params.v[0].x);
    if at.y % 2 == parity {
        return truncated(load(source, at));
    }
    return truncated(vec4<f32>(edge_directed(lines_at(at.y, parity), at.x)));
}

@fragment
fn guess_chroma(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(position.xy);
    let parity = i32(params.v[0].x);
    if at.y % 2 == parity {
        return truncated(load(source, at));
    }
    let lines = lines_at(at.y, parity);
    let upper = load(source, vec2<i32>(at.x, lines.above)).r;
    let lower = load(source, vec2<i32>(at.x, lines.below)).r;
    let far = load(source, vec2<i32>(at.x, lines.above3)).r
        + load(source, vec2<i32>(at.x, lines.below3)).r;
    let value = (9.0 * (upper + lower) - far) / 16.0;
    return truncated(vec4<f32>(min(max(value, min(upper, lower)), max(upper, lower))));
}

@fragment
fn smooth_vertical(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(position.xy);
    let above = load(source, at - vec2<i32>(0, 1)).r;
    let below = load(source, at + vec2<i32>(0, 1)).r;
    return truncated(vec4<f32>((load(source, at).r * 2.0 + above + below) * 0.25));
}

@fragment
fn downsample(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(position.xy) * 2;
    let sum = load(source, at).r
        + load(source, at + vec2<i32>(1, 0)).r
        + load(source, at + vec2<i32>(0, 1)).r
        + load(source, at + vec2<i32>(1, 1)).r;
    return truncated(vec4<f32>(sum * 0.25));
}
