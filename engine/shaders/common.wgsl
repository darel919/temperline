// SPDX-License-Identifier: AGPL-3.0-only

struct Params {
    v: array<vec4<f32>, 8>,
}

@group(1) @binding(0) var<uniform> params: Params;
@group(1) @binding(1) var linear_clamp: sampler;

@vertex
fn full(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(corner.x * 2.0 - 1.0, 1.0 - corner.y * 2.0, 0.0, 1.0);
}

fn truncated(value: vec4<f32>) -> vec4<f32> {
    return bitcast<vec4<f32>>(bitcast<vec4<u32>>(value) & vec4<u32>(0xffffe000u));
}

fn load(image: texture_2d<f32>, at: vec2<i32>) -> vec4<f32> {
    let limit = vec2<i32>(textureDimensions(image)) - 1;
    return textureLoad(image, clamp(at, vec2<i32>(0), limit), 0);
}

fn bilinear(image: texture_2d<f32>, at: vec2<f32>) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(image));
    return textureSampleLevel(image, linear_clamp, at / size, 0.0);
}

fn realness(position: f32, parity: f32) -> f32 {
    let distance = position - parity;
    return 1.0 - abs(distance - 2.0 * floor(distance / 2.0 + 0.5));
}

fn motion_at(vectors: texture_2d<f32>, at: vec2<f32>) -> vec3<f32> {
    return bilinear(vectors, (at - 4.0) / 8.0 + 0.5).xyz;
}
