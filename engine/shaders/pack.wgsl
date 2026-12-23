// SPDX-License-Identifier: AGPL-3.0-only

@group(0) @binding(0) var source: texture_2d<f32>;

fn dither(x: i32, y: i32) -> f32 {
    let hash = f32(x) * 0.7548777 + f32(y) * 0.5698403;
    return (hash - floor(hash)) - 0.5;
}

fn quantised(index: i32, row: i32) -> u32 {
    let channels = i32(params.v[0].z);
    let width = i32(textureDimensions(source).x);
    let column = index / channels;
    if column >= width {
        return 0u;
    }
    let texel = textureLoad(source, vec2<i32>(column, row), 0);
    let value = select(texel.r, texel.g, index % channels == 1);
    let shifted = value * params.v[0].x + dither(column, row);
    return u32(clamp(floor(shifted + 0.5), 0.0, params.v[0].y));
}

fn byte(offset: i32, row: i32) -> f32 {
    if params.v[0].w < 0.5 {
        return f32(quantised(offset, row)) / 255.0;
    }
    let code = quantised(offset / 2, row) << 6u;
    let shift = u32(offset % 2) * 8u;
    return f32((code >> shift) & 255u) / 255.0;
}

@fragment
fn pack(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(position.xy);
    let first = at.x * 4;
    return vec4<f32>(
        byte(first, at.y), byte(first + 1, at.y), byte(first + 2, at.y), byte(first + 3, at.y));
}
