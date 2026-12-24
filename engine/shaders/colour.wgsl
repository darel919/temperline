// SPDX-License-Identifier: AGPL-3.0-only

@group(0) @binding(0) var source_luma: texture_2d<f32>;
@group(0) @binding(1) var cb: texture_2d<f32>;
@group(0) @binding(2) var cr: texture_2d<f32>;
@group(0) @binding(3) var table: texture_2d<f32>;

const SIZE: i32 = 33;
const STEPS: f32 = 32.0;

struct Graded {
    @location(0) luma: vec4<f32>,
    @location(1) chroma: vec4<f32>,
}

fn entry(at: vec3<i32>) -> vec3<f32> {
    return textureLoad(table, vec2<i32>(at.x, at.y + SIZE * at.z), 0).rgb;
}

fn tetrahedral(colour: vec3<f32>) -> vec3<f32> {
    let position = clamp(colour, vec3<f32>(0.0), vec3<f32>(1.0)) * STEPS;
    let base = min(vec3<i32>(floor(position)), vec3<i32>(SIZE - 2));
    let f = position - vec3<f32>(base);
    var first = vec3<i32>(1, 0, 0);
    var second = vec3<i32>(1, 1, 0);
    var ordered = f;
    if f.x >= f.y {
        if f.y < f.z {
            if f.x >= f.z {
                second = vec3<i32>(1, 0, 1);
                ordered = f.xzy;
            } else {
                first = vec3<i32>(0, 0, 1);
                second = vec3<i32>(1, 0, 1);
                ordered = f.zxy;
            }
        }
    } else if f.x >= f.z {
        first = vec3<i32>(0, 1, 0);
        ordered = f.yxz;
    } else if f.y >= f.z {
        first = vec3<i32>(0, 1, 0);
        second = vec3<i32>(0, 1, 1);
        ordered = f.yzx;
    } else {
        first = vec3<i32>(0, 0, 1);
        second = vec3<i32>(0, 1, 1);
        ordered = f.zyx;
    }
    return entry(base) * (1.0 - ordered.x)
        + entry(base + first) * (ordered.x - ordered.y)
        + entry(base + second) * (ordered.y - ordered.z)
        + entry(base + vec3<i32>(1)) * ordered.z;
}

@fragment
fn apply(@builtin(position) position: vec4<f32>) -> Graded {
    let at = vec2<i32>(position.xy);
    let chroma_size = vec2<f32>(textureDimensions(cb));
    let factor = chroma_size * 2.0 / params.v[0].xy;
    let source = position.xy * factor - 0.5;
    let chroma_at = source * 0.5 + vec2<f32>(0.5, 0.25);
    let colour = vec3<f32>(
        load(source_luma, at).r, bilinear(cb, chroma_at).r, bilinear(cr, chroma_at).r);
    let graded = tetrahedral(colour);
    return Graded(truncated(vec4<f32>(graded.x)), truncated(vec4<f32>(graded.yz, 0.0, 0.0)));
}
