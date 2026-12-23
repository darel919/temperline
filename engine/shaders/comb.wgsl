// SPDX-License-Identifier: AGPL-3.0-only

@group(0) @binding(0) var fused: texture_2d<f32>;
@group(0) @binding(1) var guess: texture_2d<f32>;

@fragment
fn comb_check(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(position.xy);
    let texel = load(fused, at);
    var value = texel.r;
    let height = i32(textureDimensions(fused).y);
    let parity = i32(params.v[0].x);
    let threshold = params.v[0].y;
    if at.y % 2 != parity && at.y > 0 && at.y + 1 < height {
        let above = load(fused, at - vec2<i32>(0, 1)).r;
        let below = load(fused, at + vec2<i32>(0, 1)).r;
        let excess = max(value - max(above, below), min(above, below) - value);
        let combed = smoothstep(threshold, threshold * 2.0, excess);
        let spatial = load(guess, at).r;
        let differs = smoothstep(0.02, 0.08, abs(value - spatial));
        value = mix(value, spatial, combed * differs * (1.0 - texel.g));
    }
    return truncated(vec4<f32>(value));
}
