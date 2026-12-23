// SPDX-License-Identifier: AGPL-3.0-only

@group(0) @binding(0) var estimate: texture_2d<f32>;
@group(0) @binding(1) var residual0: texture_2d<f32>;
@group(0) @binding(2) var residual1: texture_2d<f32>;
@group(0) @binding(3) var residual2: texture_2d<f32>;
@group(0) @binding(4) var residual3: texture_2d<f32>;
@group(0) @binding(5) var residual4: texture_2d<f32>;
@group(0) @binding(6) var residual5: texture_2d<f32>;
@group(0) @binding(7) var residual6: texture_2d<f32>;
@group(0) @binding(8) var vectors0: texture_2d<f32>;
@group(0) @binding(9) var vectors1: texture_2d<f32>;
@group(0) @binding(10) var vectors2: texture_2d<f32>;
@group(0) @binding(11) var vectors3: texture_2d<f32>;
@group(0) @binding(12) var vectors4: texture_2d<f32>;
@group(0) @binding(13) var vectors5: texture_2d<f32>;
@group(0) @binding(14) var vectors6: texture_2d<f32>;

const CORRECTION_STEP: f32 = 1.0;
const CAUTION: f32 = 0.5;

fn motion_of(index: i32, at: vec2<f32>) -> vec2<f32> {
    switch index {
        case 0: {
            return motion_at(vectors0, at).xy;
        }
        case 1: {
            return motion_at(vectors1, at).xy;
        }
        case 2: {
            return motion_at(vectors2, at).xy;
        }
        case 3: {
            return motion_at(vectors3, at).xy;
        }
        case 4: {
            return motion_at(vectors4, at).xy;
        }
        case 5: {
            return motion_at(vectors5, at).xy;
        }
        default: {
            return motion_at(vectors6, at).xy;
        }
    }
}

fn found_in(index: i32, column: f32, row: i32) -> vec2<f32> {
    let at = vec2<f32>(column, f32(row) + 0.5);
    switch index {
        case 0: {
            return bilinear(residual0, at).rg;
        }
        case 1: {
            return bilinear(residual1, at).rg;
        }
        case 2: {
            return bilinear(residual2, at).rg;
        }
        case 3: {
            return bilinear(residual3, at).rg;
        }
        case 4: {
            return bilinear(residual4, at).rg;
        }
        case 5: {
            return bilinear(residual5, at).rg;
        }
        default: {
            return bilinear(residual6, at).rg;
        }
    }
}

fn contribution(index: i32, source: vec2<f32>) -> vec2<f32> {
    let observation = params.v[1 + index];
    var moved = source;
    if observation.y > 0.5 {
        moved += motion_of(index, source);
    }
    let first = observation.x + 0.5;
    let line = (moved.y - first) / 2.0;
    let row = sign(line) * floor(abs(line) + 0.5);
    let closeness = 1.0 - abs(moved.y - (row * 2.0 + first));
    let size = vec2<f32>(textureDimensions(residual0));
    if closeness <= 0.0 || row < 0.0 || row >= size.y || moved.x < 0.0 || moved.x > size.x {
        return vec2<f32>(0.0);
    }
    let found = found_in(index, moved.x, i32(row));
    let weight = closeness * found.y;
    return vec2<f32>(weight * found.x, weight);
}

@fragment
fn correct(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let known = load(estimate, vec2<i32>(position.xy)).r;
    let source = position.xy / params.v[0].xy;
    var total = vec2<f32>(0.0, CAUTION);
    for (var index = 0; index < i32(params.v[0].z); index++) {
        total += contribution(index, source);
    }
    return truncated(vec4<f32>(known + CORRECTION_STEP * total.x / total.y));
}
