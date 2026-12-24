// SPDX-License-Identifier: AGPL-3.0-only
#include <metal_stdlib>
#include "Fusion.h"
using namespace metal;

constexpr sampler nearestBlock(coord::pixel, address::clamp_to_edge, filter::nearest);

template <typename T>
static inline half2 both(T images, int first, float2 position) {
    return half2(images[first].sample(bilinear, position).r, images[first + 1].sample(bilinear, position).r);
}

kernel void fuseChroma(
    array<texture2d<half, access::sample>, 2> guess [[texture(0)]],
    array<texture2d<half, access::write>, 2> output [[texture(2)]],
    array<texture2d<half, access::sample>, 12> references [[texture(4)]],
    array<texture2d<half, access::sample>, 6> vectors [[texture(16)]],
    constant FusionParameters &parameters [[buffer(0)]],
    uint2 id [[thread_position_in_grid]])
{
    int missing = 1 - parameters.parity;
    int y = int(id.y) * 2 + missing;
    int height = output[0].get_height();
    float2 pixel = float2(id.x, y) + 0.5;
    float2 up = pixel - float2(0, 1);
    float2 down = pixel + float2(0, 1);
    half2 above = both(guess, 0, up);
    half2 below = both(guess, 0, down);
    half2 spatial = both(guess, 0, pixel);
    half2 sum = 0;
    half2 total = half(parameters.spatialWeight);
    half2 woven = 0;
    half2 low = 1;
    half2 high = 0;
    half2 motion = 0;
    StillnessCounts counts = stillnessCounts(parameters);
    float2 block = (pixel * parameters.planeScale - 4.0) / 8.0 + 0.5;
    for (int index = 0; index < parameters.referenceCount; index++) {
        if (abs(parameters.referenceDistance[index]) & 1) {
            half2 value = both(references, index * 2, pixel);
            low = min(low, value);
            high = max(high, value);
            if (abs(parameters.referenceDistance[index]) == 1) { woven += value; }
        } else {
            if (y > 0 && y < height) { motion = max(motion, abs(above - both(references, index * 2, up))); }
            if (y < height - 1) { motion = max(motion, abs(below - both(references, index * 2, down))); }
        }
        half4 found = vectors[index].sample(nearestBlock, block);
        float2 shift = float2(found.xy) / parameters.planeScale;
        float matched = float(found.z) / parameters.blockSigma;
        half share = half(realness(float(y) + shift.y, parameters.referenceParity[index])
            * parameters.distanceWeight[index] * exp(-matched * matched));
        if (share <= 0.0h) { continue; }
        float2 moved = pixel + shift;
        half2 error = (abs(above - both(references, index * 2, moved - float2(0, 1)))
            + abs(below - both(references, index * 2, moved + float2(0, 1)))) * 0.5h / half(parameters.localSigma);
        half2 weight = share * exp(-error * error);
        sum += weight * (both(references, index * 2, moved) - spatial);
        total += weight;
    }
    half2 still = 0;
    if (decides(counts)) {
        still = 1.0h - smoothstep(half2(stillLow), half2(stillHigh), max(motion, high - low));
        woven /= half(counts.nearest);
    }
    half2 value = mix(spatial + sum / total, woven, still);
    if (y > 0 && y < height - 1) {
        value = combFree(value, above, below, spatial, still, half(parameters.combThreshold));
    }
    uint2 real = uint2(id.x, id.y * 2 + parameters.parity);
    for (int plane = 0; plane < 2; plane++) {
        if (y < height) { output[plane].write(half4(value[plane]), uint2(id.x, y)); }
        if (int(real.y) < height) { output[plane].write(guess[plane].read(real), real); }
    }
}
