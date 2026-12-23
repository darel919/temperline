// SPDX-License-Identifier: AGPL-3.0-only
#include <metal_stdlib>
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

struct ScaleParameters {
    float scale;
    float offset;
    int vertical;
};

static inline float spline64(float x) {
    x = fabs(x);
    if (x < 1.0) { return ((49.0 / 41.0 * x - 6387.0 / 2911.0) * x - 3.0 / 2911.0) * x + 1.0; }
    if (x < 2.0) { x -= 1.0; return ((-24.0 / 41.0 * x + 4032.0 / 2911.0) * x - 2328.0 / 2911.0) * x; }
    if (x < 3.0) { x -= 2.0; return ((6.0 / 41.0 * x - 1008.0 / 2911.0) * x + 582.0 / 2911.0) * x; }
    if (x < 4.0) { x -= 3.0; return ((-1.0 / 41.0 * x + 168.0 / 2911.0) * x - 97.0 / 2911.0) * x; }
    return 0.0;
}

kernel void resample(
    texture2d<float, access::read> source [[texture(0)]],
    texture2d<float, access::write> target [[texture(1)]],
    constant ScaleParameters &parameters [[buffer(0)]],
    uint2 id [[thread_position_in_grid]])
{
    int2 limit = int2(source.get_width() - 1, source.get_height() - 1);
    bool vertical = parameters.vertical != 0;
    float centre = (float(vertical ? id.y : id.x) + 0.5) * parameters.scale + parameters.offset - 0.5;
    int start = int(floor(centre)) - 3;
    float4 sum = float4(0);
    float total = 0;
    for (int tap = 0; tap < 8; tap++) {
        int sample = start + tap;
        float weight = spline64(float(sample) - centre);
        int2 position = vertical ? int2(id.x, sample) : int2(sample, id.y);
        sum += weight * source.read(uint2(clamp(position, int2(0), limit)));
        total += weight;
    }
    target.write(sum / total, id);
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

struct SharpenParameters {
    float strength;
    float noise;
};

static inline float soft(float value, float threshold) {
    return sign(value) * max(fabs(value) - threshold, 0.0);
}

kernel void sharpen(
    texture2d<float, access::read> source [[texture(0)]],
    texture2d<float, access::write> target [[texture(1)]],
    constant SharpenParameters &parameters [[buffer(0)]],
    uint2 id [[thread_position_in_grid]])
{
    int2 limit = int2(source.get_width() - 1, source.get_height() - 1);
    float centre = source.read(id).r;
    float low = centre;
    float high = centre;
    float near = 0;
    float wide = 0;
    for (int dy = -2; dy <= 2; dy++) {
        for (int dx = -2; dx <= 2; dx++) {
            float value = source.read(uint2(clamp(int2(id) + int2(dx, dy), int2(0), limit))).r;
            const float binomial[5] = { 1, 4, 6, 4, 1 };
            wide += value * binomial[dx + 2] * binomial[dy + 2] / 256.0;
            if (abs(dx) <= 1 && abs(dy) <= 1) {
                near += value * float((2 - abs(dx)) * (2 - abs(dy))) / 16.0;
                low = min(low, value);
                high = max(high, value);
            }
        }
    }
    float detail = soft(centre - near, parameters.noise) * 0.7 + soft(near - wide, parameters.noise) * 0.5;
    float shade = smoothstep(0.08, 0.25, centre);
    float result = centre + detail * parameters.strength * (0.35 + 0.65 * shade);
    target.write(float4(clamp(result, low - 0.006, high + 0.006)), id);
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
