// SPDX-License-Identifier: AGPL-3.0-only
#include <metal_stdlib>
#include "BlockMotion.h"
using namespace metal;

constexpr sampler smoothPixels(coord::pixel, address::clamp_to_edge, filter::linear);

struct SteadyLumaParameters {
    int referenceCount;
    float weight[6];
    float patchSigma;
    float pointSigma;
    float blockSigma;
};

static inline half4 patch(texture2d<half, access::sample> image, float2 at) {
    return half4(
        image.sample(smoothPixels, at + float2(-1.0, -0.5)).r,
        image.sample(smoothPixels, at + float2(0.5, -1.0)).r,
        image.sample(smoothPixels, at + float2(1.0, 0.5)).r,
        image.sample(smoothPixels, at + float2(-0.5, 1.0)).r);
}

kernel void steadyLuma(
    texture2d<half, access::sample> luma [[texture(0)]],
    texture2d<half, access::write> target [[texture(1)]],
    array<texture2d<half, access::sample>, 6> references [[texture(2)]],
    array<texture2d<float, access::sample>, 6> vectors [[texture(8)]],
    constant SteadyLumaParameters &parameters [[buffer(0)]],
    uint2 id [[thread_position_in_grid]])
{
    float2 pixel = float2(id) + 0.5;
    half centre = luma.read(id).r;
    half4 around = patch(luma, pixel);
    half3 scale = half3(1.0 / float3(parameters.patchSigma, parameters.pointSigma, parameters.blockSigma));
    half sum = centre;
    half total = 1;
    for (int index = 0; index < parameters.referenceCount; index++) {
        float3 motion = motionAt(vectors[index], pixel);
        float2 at = pixel + motion.xy;
        half shape = dot(abs(patch(references[index], at) - around), half4(0.25h));
        half value = references[index].sample(smoothPixels, at).r;
        half3 distance = half3(shape, value - centre, half(motion.z)) * scale;
        half weight = half(parameters.weight[index]) * exp(-dot(distance, distance));
        sum += weight * value;
        total += weight;
    }
    target.write(half4(sum / total), id);
}
