// SPDX-License-Identifier: AGPL-3.0-only

@group(0) @binding(0) var source: texture_2d<f32>;

const FARTHEST: f32 = 1.0e6;

fn spline64(value: f32) -> f32 {
    var x = abs(value);
    if x < 1.0 {
        return ((49.0 / 41.0 * x - 6387.0 / 2911.0) * x - 3.0 / 2911.0) * x + 1.0;
    }
    if x < 2.0 {
        x -= 1.0;
        return ((-24.0 / 41.0 * x + 4032.0 / 2911.0) * x - 2328.0 / 2911.0) * x;
    }
    if x < 3.0 {
        x -= 2.0;
        return ((6.0 / 41.0 * x - 1008.0 / 2911.0) * x + 582.0 / 2911.0) * x;
    }
    if x < 4.0 {
        x -= 3.0;
        return ((-1.0 / 41.0 * x + 168.0 / 2911.0) * x - 97.0 / 2911.0) * x;
    }
    return 0.0;
}

fn kernel_start(centre: f32) -> i32 {
    return i32(floor(centre)) - 3;
}

fn kernel_weights(centre: f32) -> array<f32, 8> {
    let start = kernel_start(centre);
    var weights: array<f32, 8>;
    for (var tap = 0; tap < 8; tap++) {
        weights[tap] = spline64(f32(start + tap) - centre);
    }
    return weights;
}

@fragment
fn resample(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let vertical = params.v[0].z > 0.5;
    let index = select(position.x, position.y, vertical);
    let centre = clamp(index * params.v[0].x + params.v[0].y - 0.5, -FARTHEST, FARTHEST);
    var weights = kernel_weights(centre);
    let start = kernel_start(centre);
    var at = vec2<i32>(position.xy);
    var sum = vec4<f32>(0.0);
    var total = 0.0;
    for (var tap = 0; tap < 8; tap++) {
        if vertical {
            at.y = start + tap;
        } else {
            at.x = start + tap;
        }
        sum += weights[tap] * load(source, at);
        total += weights[tap];
    }
    return truncated(sum / total);
}

@fragment
fn warp(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    var at = position.xy;
    if params.v[1].z > 0.5 {
        at = vec2<f32>(at.x * 2.0 - 0.5, at.y * 2.0);
    }
    let raw = params.v[0].xy * at.x + params.v[0].zw * at.y + params.v[1].xy - 0.5;
    let centre = clamp(raw, vec2<f32>(-FARTHEST), vec2<f32>(FARTHEST));
    var across = kernel_weights(centre.x);
    var down = kernel_weights(centre.y);
    let start = vec2<i32>(kernel_start(centre.x), kernel_start(centre.y));
    var sum = vec4<f32>(0.0);
    var total = 0.0;
    for (var row = 0; row < 8; row++) {
        for (var column = 0; column < 8; column++) {
            let weight = down[row] * across[column];
            sum += weight * load(source, start + vec2<i32>(column, row));
            total += weight;
        }
    }
    return truncated(sum / total);
}
