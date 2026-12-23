// SPDX-License-Identifier: AGPL-3.0-only

@group(0) @binding(0) var luma: texture_2d<f32>;
@group(0) @binding(1) var cb: texture_2d<f32>;
@group(0) @binding(2) var cr: texture_2d<f32>;

const UNLIKE_COLOUR: f32 = 64.0 / 255.0;

struct Planes {
    @location(0) cb: vec4<f32>,
    @location(1) cr: vec4<f32>,
}

fn colour_at(at: vec2<i32>, field_step: i32) -> vec3<f32> {
    var row = at.y * 2;
    if field_step == 2 {
        row = (at.y >> 1u) * 4 + (at.y & 1);
    }
    return vec3<f32>(load(luma, vec2<i32>(at.x * 2, row)).r, load(cb, at).r, load(cr, at).r);
}

@fragment
fn calm(@builtin(position) position: vec4<f32>) -> Planes {
    let centre = vec2<i32>(position.xy);
    let field_step = i32(params.v[0].x);
    let size = vec2<i32>(textureDimensions(cb));
    let own = colour_at(centre, field_step);
    var columns = array<i32, 7>(-5, -3, -1, 0, 1, 3, 5);
    var sum = vec2<f32>(0.0);
    var total = 0.0;
    for (var line = -2; line <= 2; line++) {
        for (var index = 0; index < 7; index++) {
            let other = centre + vec2<i32>(columns[index], line * field_step);
            if any(other < vec2<i32>(0)) || any(other >= size) {
                continue;
            }
            let found = colour_at(other, field_step);
            let difference = dot(abs(found - own), vec3<f32>(1.0));
            let weight = clamp(2.0 - 2.0 * difference / UNLIKE_COLOUR, 0.0, 1.0);
            sum += found.yz * weight;
            total += weight;
        }
    }
    let result = sum / total;
    return Planes(truncated(vec4<f32>(result.x)), truncated(vec4<f32>(result.y)));
}
