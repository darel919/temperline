// SPDX-License-Identifier: AGPL-3.0-only
#include <metal_stdlib>
#include "Spline.h"
using namespace metal;

struct ScaleParameters {
    float scale;
    float offset;
    int vertical;
};

static inline int firstTap(uint along, constant ScaleParameters &parameters) {
    return int(floor((float(along) + 0.5) * parameters.scale + parameters.offset - 0.5)) - 3;
}

kernel void scaleWeights(
    texture2d<float, access::write> table [[texture(0)]],
    constant ScaleParameters &parameters [[buffer(0)]],
    uint2 id [[thread_position_in_grid]])
{
    float centre = (float(id.x) + 0.5) * parameters.scale + parameters.offset - 0.5;
    int start = firstTap(id.x, parameters);
    float weights[8];
    float total = 0;
    for (int tap = 0; tap < 8; tap++) {
        weights[tap] = spline64(float(start + tap) - centre);
        total += weights[tap];
    }
    int at = id.y * 4;
    table.write(float4(weights[at], weights[at + 1], weights[at + 2], weights[at + 3]) / total, id);
}

template <bool vertical>
static inline half2 taps(
    texture2d<half, access::read> source, texture2d<half, access::read> table,
    constant ScaleParameters &parameters, uint2 id)
{
    uint along = vertical ? id.y : id.x;
    int start = firstTap(along, parameters);
    half4 first = table.read(uint2(along, 0));
    half4 second = table.read(uint2(along, 1));
    int last = int(vertical ? source.get_height() : source.get_width()) - 1;
    half2 sum = 0;
#pragma unroll
    for (int tap = 0; tap < 8; tap++) {
        uint at = uint(clamp(start + tap, 0, last));
        half2 found = source.read(vertical ? uint2(id.x, at) : uint2(at, id.y)).xy;
        sum += (tap < 4 ? first[tap & 3] : second[tap & 3]) * found;
    }
    return sum;
}

kernel void scaleAcross(
    texture2d<half, access::read> source [[texture(0)]],
    texture2d<half, access::write> target [[texture(1)]],
    texture2d<half, access::read> table [[texture(2)]],
    constant ScaleParameters &parameters [[buffer(0)]],
    uint2 id [[thread_position_in_grid]])
{
    target.write(half4(taps<false>(source, table, parameters, id), 0, 1), id);
}

kernel void scaleDown(
    texture2d<half, access::read> source [[texture(0)]],
    texture2d<half, access::write> target [[texture(1)]],
    texture2d<half, access::read> table [[texture(2)]],
    constant ScaleParameters &parameters [[buffer(0)]],
    uint2 id [[thread_position_in_grid]])
{
    target.write(half4(taps<true>(source, table, parameters, id), 0, 1), id);
}
