// SPDX-License-Identifier: AGPL-3.0-only

@group(0) @binding(0) var current: texture_2d<f32>;
@group(0) @binding(1) var reference0: texture_2d<f32>;
@group(0) @binding(2) var reference1: texture_2d<f32>;
@group(0) @binding(3) var reference2: texture_2d<f32>;
@group(0) @binding(4) var reference3: texture_2d<f32>;
@group(0) @binding(5) var seeds0: texture_2d<f32>;
@group(0) @binding(6) var seeds1: texture_2d<f32>;
@group(0) @binding(7) var seeds2: texture_2d<f32>;
@group(0) @binding(8) var seeds3: texture_2d<f32>;

const SETTLED: f32 = 0.006;
const COARSEST: i32 = 0;
const DESCEND: i32 = 1;

var<private> values: array<f32, 32>;
var<private> origin: vec2<f32>;
var<private> predicted: vec2<f32>;
var<private> best: vec2<f32>;
var<private> least: f32;
var<private> matched: f32;
var<private> tried: array<vec2<f32>, 5>;
var<private> slot: i32;

struct Vectors {
    @location(0) first: vec4<f32>,
    @location(1) second: vec4<f32>,
    @location(2) third: vec4<f32>,
    @location(3) fourth: vec4<f32>,
}

fn seed_at(at: vec2<i32>) -> vec2<f32> {
    switch slot {
        case 0: {
            return load(seeds0, at).xy;
        }
        case 1: {
            return load(seeds1, at).xy;
        }
        case 2: {
            return load(seeds2, at).xy;
        }
        default: {
            return load(seeds3, at).xy;
        }
    }
}

fn sample_offset(index: i32) -> vec2<f32> {
    let row = index / 4;
    return vec2<f32>(f32((index % 4) * 4 + 2 * (row & 1)), f32(row * 2));
}

fn error_against(reference: texture_2d<f32>, vector: vec2<f32>) -> f32 {
    let size = vec2<f32>(textureDimensions(current));
    let base = (origin + vector + 0.5) / size;
    var sum = 0.0;
    for (var index = 0; index < 32; index++) {
        let at = base + sample_offset(index) / size;
        sum += abs(values[index] - textureSampleLevel(reference, linear_clamp, at, 0.0).r);
    }
    return sum / 32.0;
}

fn block_error(vector: vec2<f32>) -> f32 {
    switch slot {
        case 0: {
            return error_against(reference0, vector);
        }
        case 1: {
            return error_against(reference1, vector);
        }
        case 2: {
            return error_against(reference2, vector);
        }
        default: {
            return error_against(reference3, vector);
        }
    }
}

fn consider(candidate: vec2<f32>) {
    let away = length(candidate - predicted);
    let raw = block_error(candidate);
    let error = raw + params.v[0].w * away;
    if error < least {
        least = error;
        matched = raw;
        best = candidate;
    }
}

fn seed(cell: vec2<i32>, mode: i32) {
    let halve = select(1, 2, mode == DESCEND);
    let base = cell / halve;
    let scale = f32(halve);
    predicted = seed_at(base) * scale;
    var offsets = array<vec2<i32>, 5>(
        vec2<i32>(0, 0), vec2<i32>(-1, 0), vec2<i32>(1, 0), vec2<i32>(0, -1), vec2<i32>(0, 1));
    for (var index = 0; index < 5; index++) {
        var candidate = seed_at(base + offsets[index]) * scale;
        if mode == DESCEND {
            candidate = round(candidate);
        }
        var repeated = all(candidate == best);
        for (var earlier = 0; earlier < index; earlier++) {
            repeated = repeated || all(candidate == tried[earlier]);
        }
        tried[index] = candidate;
        if !repeated {
            consider(candidate);
        }
    }
}

fn walk() {
    let integer_steps = i32(params.v[0].y);
    let steps = integer_steps + i32(params.v[0].z);
    var ring = array<vec2<f32>, 4>(
        vec2<f32>(-1.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, -1.0), vec2<f32>(0.0, 1.0));
    var size = 1.0;
    var behind = best;
    for (var iteration = 0; iteration < steps; iteration++) {
        if least <= SETTLED {
            break;
        }
        if iteration >= integer_steps {
            size *= 0.5;
        }
        let centre = best;
        for (var direction = 0; direction < 4; direction++) {
            let candidate = centre + ring[direction] * size;
            if any(candidate != behind) {
                consider(candidate);
            }
        }
        behind = centre;
        if all(best == centre) && iteration < integer_steps - 1 {
            iteration = integer_steps - 1;
        }
    }
}

fn searched(cell: vec2<i32>) -> vec4<f32> {
    predicted = vec2<f32>(0.0);
    best = vec2<f32>(0.0);
    least = block_error(best);
    matched = least;
    let mode = i32(params.v[0].x);
    if params.v[1].x > 0.5 && mode != COARSEST {
        seed(cell, mode);
    }
    walk();
    return truncated(vec4<f32>(best, matched, 0.0));
}

@fragment
fn search(@builtin(position) position: vec4<f32>) -> Vectors {
    let cell = vec2<i32>(position.xy);
    let corner = cell * 8 - 4;
    origin = vec2<f32>(corner);
    for (var index = 0; index < 32; index++) {
        values[index] = load(current, corner + vec2<i32>(sample_offset(index))).r;
    }
    var found: array<vec4<f32>, 4>;
    for (var index = 0; index < i32(params.v[1].y); index++) {
        slot = index;
        found[index] = searched(cell);
    }
    return Vectors(found[0], found[1], found[2], found[3]);
}
