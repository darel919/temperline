// SPDX-License-Identifier: AGPL-3.0-only
#include <metal_stdlib>
#include "Fusion.h"
using namespace metal;

constant int cellWidth = 8;
constant int apron = 4;
constant half levelShare = 0.25h;

static inline half3 spread(half value, uint lane, uint column) {
    half left = simd_shuffle(value, ushort(column > 0 ? lane - 1 : lane));
    half right = simd_shuffle(value, ushort(column < 7 ? lane + 1 : lane));
    return half3(left, value, right);
}

kernel void fuseCells(
    texture2d<half, access::sample> guess [[texture(0)]],
    texture2d<half, access::write> output [[texture(1)]],
    array<texture2d<half, access::sample>, 6> references [[texture(2)]],
    array<texture2d<half, access::read>, 6> vectors [[texture(8)]],
    constant FusionParameters &parameters [[buffer(0)]],
    uint2 group [[threadgroup_position_in_grid]],
    uint lane [[thread_index_in_simdgroup]])
{
    uint2 local = uint2(lane % cellWidth, lane / cellWidth);
    int2 cell = int2(group) - 1;
    int width = output.get_width();
    int height = output.get_height();
    int count = parameters.referenceCount;
    int missing = 1 - parameters.parity;
    int slot = lane >> 2;
    int corner = lane & 3;
    half4 own = half4(0);
    if (slot < count) {
        int2 limit = int2(vectors[slot].get_width() - 1, vectors[slot].get_height() - 1);
        own = vectors[slot].read(uint2(clamp(cell + int2(corner & 1, corner >> 1), int2(0), limit)));
        float matched = float(own.z) / parameters.blockSigma;
        own.z = half(realness(float(missing) + float(own.y), parameters.referenceParity[slot])
            * parameters.distanceWeight[slot] * exp(-matched * matched));
    }
    int x = cell.x * cellWidth + apron + int(local.x);
    int pair = cell.y * cellWidth + apron + int(local.y) * 2;
    int y = pair + missing;
    int real = pair + parameters.parity;
    bool inside = x >= 0 && x < width && pair >= 0 && pair < height;
    float2 pixel = float2(x, y) + 0.5;
    half above = guess.sample(bilinear, pixel - float2(0, 1)).r;
    half below = guess.sample(bilinear, pixel + float2(0, 1)).r;
    half spatial = guess.sample(bilinear, pixel).r;
    StillnessCounts counts = stillnessCounts(parameters);
    half still = 0;
    half woven = 0;
    if (decides(counts)) {
        half low = 1;
        half high = 0;
        for (int index = 0; index < count; index++) {
            int distance = abs(parameters.referenceDistance[index]);
            if ((distance & 1) == 0) { continue; }
            half value = references[index].sample(bilinear, pixel).r;
            low = min(low, value);
            high = max(high, value);
            if (distance == 1) { woven += value; }
        }
        woven /= half(counts.nearest);
        half motion = high - low;
        if (simd_any(motion < stillHigh)) {
            for (int index = 0; index < count; index++) {
                if ((abs(parameters.referenceDistance[index]) & 1) == 1) { continue; }
                half up = y > 0 ? abs(above - references[index].sample(bilinear, pixel - float2(0, 1)).r) : 0.0h;
                half down = y < height - 1 ? abs(below - references[index].sample(bilinear, pixel + float2(0, 1)).r) : 0.0h;
                motion = max3(motion, up, down);
            }
            half3 around = spread(motion, lane, local.x);
            still = 1.0h - smoothstep(stillLow, stillHigh, max3(around.x, around.y, around.z));
        }
    }
    half value = woven;
    if (!simd_all(still >= 1.0h || !inside)) {
        float2 blend = (float2(local) * float2(1, 2) + float2(0, missing) + 0.5) / float(cellWidth);
        int nearest = (blend.x >= 0.5 ? 1 : 0) + (blend.y >= 0.5 ? 2 : 0);
        half sum = 0;
        half total = half(parameters.spatialWeight);
        for (int index = 0; index < count; index++) {
            half4 found[4];
            half strongest = 0;
            for (int at = 0; at < 4; at++) {
                found[at] = simd_shuffle(own, ushort(index * 4 + at));
                strongest = max(strongest, found[at].z);
            }
            if (strongest <= 0.0h) { continue; }
            float2 moved = pixel + float2(found[nearest].xy);
            half up = references[index].sample(bilinear, moved - float2(0, 1)).r - above;
            half down = references[index].sample(bilinear, moved + float2(0, 1)).r - below;
            half expected = spatial + levelShare * (up + down);
            half3 around = spread(abs(up) + abs(down), lane, local.x);
            float error = float(around.x + around.y + around.z) / 6.0 / parameters.localSigma;
            half trust = half(exp(-error * error));
            if (all(found[0].xy == found[1].xy) && all(found[0].xy == found[2].xy) && all(found[0].xy == found[3].xy)) {
                half upper = mix(found[0].z, found[1].z, half(blend.x));
                half lower = mix(found[2].z, found[3].z, half(blend.x));
                half weight = mix(upper, lower, half(blend.y)) * trust;
                sum += weight * (references[index].sample(bilinear, pixel + float2(found[0].xy)).r - expected);
                total += weight;
                continue;
            }
            for (int at = 0; at < 4; at++) {
                if (found[at].z <= 0.0h) { continue; }
                float along = (at & 1) ? blend.x : 1.0 - blend.x;
                float beside = (at >> 1) ? blend.y : 1.0 - blend.y;
                half weight = half(along * beside) * found[at].z * trust;
                sum += weight * (references[index].sample(bilinear, pixel + float2(found[at].xy)).r - expected);
                total += weight;
            }
        }
        value = mix(spatial + sum / total, woven, still);
        if (y > 0 && y < height - 1) {
            value = combFree(value, above, below, spatial, still, half(parameters.combThreshold));
        }
    }
    if (!inside) { return; }
    output.write(half4(value), uint2(x, y));
    output.write(guess.read(uint2(x, real)), uint2(x, real));
}
