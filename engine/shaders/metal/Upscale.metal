// SPDX-License-Identifier: AGPL-3.0-only
#include <metal_stdlib>
using namespace metal;

kernel void storePair(
    texture2d<float, access::read> cb [[texture(0)]],
    texture2d<float, access::read> cr [[texture(1)]],
    texture2d<float, access::write> target [[texture(2)]],
    uint2 id [[thread_position_in_grid]])
{
    target.write(float4(cb.read(id).r, cr.read(id).r, 0, 0), id);
}

constexpr sampler smoothPixels(coord::pixel, address::clamp_to_edge, filter::linear);

kernel void blendUpscale(
    texture2d<half, access::read> detail [[texture(0)]],
    texture2d<half, access::sample> upscaled [[texture(1)]],
    texture2d<half, access::write> target [[texture(2)]],
    constant float &share [[buffer(0)]],
    uint2 id [[thread_position_in_grid]])
{
    float2 step = float2(upscaled.get_width(), upscaled.get_height())
        / float2(target.get_width(), target.get_height());
    float2 at = (float2(id) + 0.5) * step;
    float2 reach = step * 0.25;
    half sum = upscaled.sample(smoothPixels, at - reach).r
        + upscaled.sample(smoothPixels, at + reach).r
        + upscaled.sample(smoothPixels, at + float2(reach.x, -reach.y)).r
        + upscaled.sample(smoothPixels, at + float2(-reach.x, reach.y)).r;
    target.write(half4(mix(detail.read(id).r, sum * 0.25h, half(share))), id);
}
