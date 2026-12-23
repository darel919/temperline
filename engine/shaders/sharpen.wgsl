// SPDX-License-Identifier: AGPL-3.0-only

@group(0) @binding(0) var source: texture_2d<f32>;

const RINGING: f32 = 0.006;

fn soft(value: f32, threshold: f32) -> f32 {
    let beyond = max(abs(value) - threshold, 0.0);
    return select(beyond, -beyond, value < 0.0);
}

@fragment
fn sharpen(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(position.xy);
    let centre = load(source, at).r;
    var binomial = array<f32, 5>(1.0, 4.0, 6.0, 4.0, 1.0);
    var low = centre;
    var high = centre;
    var near = 0.0;
    var wide = 0.0;
    for (var dy = -2; dy <= 2; dy++) {
        for (var dx = -2; dx <= 2; dx++) {
            let value = load(source, at + vec2<i32>(dx, dy)).r;
            wide += value * binomial[dx + 2] * binomial[dy + 2] / 256.0;
            if abs(dx) <= 1 && abs(dy) <= 1 {
                near += value * f32((2 - abs(dx)) * (2 - abs(dy))) / 16.0;
                low = min(low, value);
                high = max(high, value);
            }
        }
    }
    let noise = params.v[0].y;
    let detail = soft(centre - near, noise) * 0.7 + soft(near - wide, noise) * 0.5;
    let shade = smoothstep(0.08, 0.25, centre);
    let result = centre + detail * params.v[0].x * (0.35 + 0.65 * shade);
    return truncated(vec4<f32>(min(max(result, low - RINGING), high + RINGING)));
}
