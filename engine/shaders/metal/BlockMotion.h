// SPDX-License-Identifier: AGPL-3.0-only
#pragma once
#include <metal_stdlib>

static inline metal::float3 motionAt(
    metal::texture2d<float, metal::access::sample> vectors, metal::float2 lumaPixel)
{
    constexpr metal::sampler blocks(
        metal::coord::pixel, metal::address::clamp_to_edge, metal::filter::linear);
    return vectors.sample(blocks, (lumaPixel - 4.0) / 8.0 + 0.5).xyz;
}
