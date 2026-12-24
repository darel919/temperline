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

fn packed(row: i32, first: i32) -> vec4<f32> {
    let mode = i32(params.v[0].w);
    if mode == 1 {
        let low = quantised(first / 2, row) << 6u;
        let high = quantised(first / 2 + 1, row) << 6u;
        return vec4<f32>(
            f32(low & 255u), f32(low >> 8u), f32(high & 255u), f32(high >> 8u));
    }
    var codes = vec4<u32>(
        quantised(first, row), quantised(first + 1, row),
        quantised(first + 2, row), quantised(first + 3, row));
    if mode == 2 {
        codes = min((codes + vec4<u32>(2u)) >> vec4<u32>(2u), vec4<u32>(255u));
    }
    return vec4<f32>(codes);
}

@fragment
fn pack(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(position.xy);
    return packed(at.y, at.x * 4) / 255.0;
}
