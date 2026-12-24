// SPDX-License-Identifier: AGPL-3.0-only
#include <metal_stdlib>
#include "Spline.h"
using namespace metal;

constexpr sampler bilinear(coord::pixel, address::clamp_to_edge, filter::linear);

static inline float3 tetrahedral(texture3d<float, access::read> table, float3 colour) {
    float3 position = clamp(colour, 0.0, 1.0) * 32.0;
    int3 base = min(int3(floor(position)), int3(31));
    float3 f = position - float3(base);
    int3 step1;
    int3 step2;
    float3 ordered;
    if (f.x >= f.y) {
        if (f.y >= f.z) { step1 = int3(1, 0, 0); step2 = int3(1, 1, 0); ordered = f.xyz; }
        else if (f.x >= f.z) { step1 = int3(1, 0, 0); step2 = int3(1, 0, 1); ordered = f.xzy; }
        else { step1 = int3(0, 0, 1); step2 = int3(1, 0, 1); ordered = f.zxy; }
    } else {
        if (f.x >= f.z) { step1 = int3(0, 1, 0); step2 = int3(1, 1, 0); ordered = f.yxz; }
        else if (f.y >= f.z) { step1 = int3(0, 1, 0); step2 = int3(0, 1, 1); ordered = f.yzx; }
        else { step1 = int3(0, 0, 1); step2 = int3(0, 1, 1); ordered = f.zyx; }
    }
    float3 c0 = table.read(uint3(base)).rgb;
    float3 c1 = table.read(uint3(base + step1)).rgb;
    float3 c2 = table.read(uint3(base + step2)).rgb;
    float3 c3 = table.read(uint3(base + 1)).rgb;
    return c0 * (1.0 - ordered.x) + c1 * (ordered.x - ordered.y) + c2 * (ordered.y - ordered.z) + c3 * ordered.z;
}

kernel void applyColour(
    texture2d<float, access::read> luma [[texture(0)]],
    texture2d<float, access::sample> cb [[texture(1)]],
    texture2d<float, access::sample> cr [[texture(2)]],
    texture3d<float, access::read> table [[texture(3)]],
    texture2d<float, access::write> lumaOut [[texture(4)]],
    texture2d<float, access::write> chromaOut [[texture(5)]],
    uint2 id [[thread_position_in_grid]])
{
    float2 factor = float2(cb.get_width(), cb.get_height()) * 2.0 / float2(lumaOut.get_width(), lumaOut.get_height());
    float2 source = (float2(id) + 0.5) * factor - 0.5;
    float2 chroma = source * 0.5 + float2(0.5, 0.25);
    float3 colour = float3(luma.read(id).r, cb.sample(bilinear, chroma).r, cr.sample(bilinear, chroma).r);
    float3 graded = tetrahedral(table, colour);
    lumaOut.write(float4(graded.x), id);
    chromaOut.write(float4(graded.y, graded.z, 0, 0), id);
}

struct WarpParameters {
    float2 columnX;
    float2 columnY;
    float2 offset;
    int chroma;
};

kernel void warp(
    texture2d<float, access::read> source [[texture(0)]],
    texture2d<float, access::write> target [[texture(1)]],
    constant WarpParameters &parameters [[buffer(0)]],
    uint2 id [[thread_position_in_grid]])
{
    float2 output = parameters.chroma != 0
        ? (float2(id) + 0.5) * 2.0 - float2(0.5, 0.0)
        : float2(id) + 0.5;
    float2 centre = parameters.columnX * output.x + parameters.columnY * output.y + parameters.offset - 0.5;
    int2 limit = int2(source.get_width() - 1, source.get_height() - 1);
    int2 start = int2(floor(centre)) - 3;
    float4 sum = float4(0);
    float total = 0;
    for (int y = 0; y < 8; y++) {
        float vertical = spline64(float(start.y + y) - centre.y);
        for (int x = 0; x < 8; x++) {
            float weight = vertical * spline64(float(start.x + x) - centre.x);
            sum += weight * source.read(uint2(clamp(start + int2(x, y), int2(0), limit)));
            total += weight;
        }
    }
    target.write(sum / total, id);
}

constexpr sampler sharpenSampler(coord::pixel, address::clamp_to_edge, filter::linear);

struct SharpenParameters {
    float strength;
    float noise;
};

static inline half soft(half value, half threshold) {
    return sign(value) * max(abs(value) - threshold, 0.0h);
}

static inline half3 threeAcross(texture2d<half, access::sample> source, float2 centre) {
    return half3(
        source.sample(sharpenSampler, centre + float2(-1, 0)).r,
        source.sample(sharpenSampler, centre).r,
        source.sample(sharpenSampler, centre + float2(1, 0)).r);
}

static inline half binomialBlur(texture2d<half, access::sample> source, float2 at, half centre) {
    const float outer = 1.2;
    half corners = source.sample(sharpenSampler, at + float2(-outer, -outer)).r
        + source.sample(sharpenSampler, at + float2(outer, -outer)).r
        + source.sample(sharpenSampler, at + float2(-outer, outer)).r
        + source.sample(sharpenSampler, at + float2(outer, outer)).r;
    half sides = source.sample(sharpenSampler, at + float2(-outer, 0)).r
        + source.sample(sharpenSampler, at + float2(outer, 0)).r
        + source.sample(sharpenSampler, at + float2(0, -outer)).r
        + source.sample(sharpenSampler, at + float2(0, outer)).r;
    return (corners * 25.0h + sides * 30.0h + centre * 36.0h) / 256.0h;
}

kernel void sharpen(
    texture2d<half, access::sample> source [[texture(0)]],
    texture2d<half, access::write> target [[texture(1)]],
    constant SharpenParameters &parameters [[buffer(0)]],
    uint2 id [[thread_position_in_grid]])
{
    float2 at = float2(id) + 0.5;
    half3 above = threeAcross(source, at - float2(0, 1));
    half3 line = threeAcross(source, at);
    half3 below = threeAcross(source, at + float2(0, 1));
    half centre = line.y;
    half3 columns = above + 2.0h * line + below;
    half near = (columns.x + 2.0h * columns.y + columns.z) / 16.0h;
    half wide = binomialBlur(source, at, centre);
    half3 low = min3(above, line, below);
    half3 high = max3(above, line, below);
    half noise = half(parameters.noise);
    half detail = soft(centre - near, noise) * 0.7h + soft(near - wide, noise) * 0.5h;
    half shade = smoothstep(0.08h, 0.25h, centre);
    half result = centre + detail * half(parameters.strength) * (0.35h + 0.65h * shade);
    target.write(half4(clamp(result, min3(low.x, low.y, low.z) - 0.006h, max3(high.x, high.y, high.z) + 0.006h)), id);
}

struct StoreParameters {
    float scale;
    float maximum;
    float step;
};

static inline float threshold(uint2 position) {
    float hash = fract(dot(float2(position), float2(0.7548776662, 0.5698402909)));
    return hash - 0.5;
}

kernel void storePlane(
    texture2d<float, access::read> source [[texture(0)]],
    texture2d<float, access::write> target [[texture(1)]],
    constant StoreParameters &parameters [[buffer(0)]],
    uint2 id [[thread_position_in_grid]])
{
    float4 value = source.read(id);
    float2 code = value.xy * parameters.scale + threshold(id);
    float2 quantised = clamp(floor(code + 0.5), 0.0, parameters.maximum) * parameters.step;
    target.write(float4(quantised, 0, 0), id);
}
