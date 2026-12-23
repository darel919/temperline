// SPDX-License-Identifier: AGPL-3.0-only

@group(0) @binding(0) var estimate: texture_2d<f32>;
@group(0) @binding(1) var field: texture_2d<f32>;
@group(0) @binding(2) var vectors: texture_2d<f32>;

const BLOCK_AGREEMENT: f32 = 9.0 / 255.0;

fn expected_at(at: vec2<f32>, factor: vec2<f32>) -> f32 {
    let spread = sqrt(max(factor * factor - 1.0, vec2<f32>(0.0)));
    var expected = 0.0;
    for (var row = -1; row <= 1; row++) {
        for (var column = -1; column <= 1; column++) {
            let offset = vec2<f32>(f32(column), f32(row)) / 3.0 * spread;
            expected += bilinear(estimate, at * factor + offset).r;
        }
    }
    return expected / 9.0;
}

@fragment
fn residual(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(position.xy);
    let line = at.y * 2 + i32(params.v[0].x);
    let recorded = vec2<f32>(f32(at.x), f32(line)) + 0.5;
    var moved = recorded;
    var error = 0.0;
    if params.v[0].w > 0.5 {
        for (var step = 0; step < 2; step++) {
            let motion = motion_at(vectors, moved);
            moved = recorded - motion.xy;
            error = motion.z;
        }
    }
    let size = vec2<f32>(textureDimensions(field));
    if any(moved < vec2<f32>(0.0)) || any(moved > size) {
        return vec4<f32>(0.0);
    }
    let expected = expected_at(moved, params.v[0].yz);
    let block = error / BLOCK_AGREEMENT;
    let found = load(field, vec2<i32>(at.x, line)).r;
    return truncated(vec4<f32>(found - expected, exp(-block * block), 0.0, 0.0));
}
