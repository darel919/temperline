// SPDX-License-Identifier: AGPL-3.0-only
#include <metal_stdlib>
#include "BlockMotion.h"
using namespace metal;

struct ColourCleanupParameters {
    int fieldStep;
};

constant float unlikeColour = 64.0 / 255.0;
constant int columns[7] = {-5, -3, -1, 0, 1, 3, 5};

static inline float lumaAt(texture2d<float, access::read> luma, int2 chroma, int fieldStep) {
    int row = fieldStep == 2 ? (chroma.y >> 1) * 4 + (chroma.y & 1) : chroma.y * 2;
    return luma.read(uint2(chroma.x * 2, row)).r;
}

kernel void calmColour(
    texture2d<float, access::read> luma [[texture(0)]],
    texture2d<float, access::read> cb [[texture(1)]],
    texture2d<float, access::read> cr [[texture(2)]],
    texture2d<float, access::write> calmCb [[texture(3)]],
    texture2d<float, access::write> calmCr [[texture(4)]],
    constant ColourCleanupParameters &parameters [[buffer(0)]],
    uint2 id [[thread_position_in_grid]])
{
    int2 centre = int2(id);
    int2 limit = int2(cb.get_width() - 1, cb.get_height() - 1);
    float3 own = float3(lumaAt(luma, centre, parameters.fieldStep), cb.read(id).r, cr.read(id).r);
    float2 sum = float2(0);
    float total = 0;
    for (int line = -2; line <= 2; line++) {
        for (int column : columns) {
            int2 other = centre + int2(column, line * parameters.fieldStep);
            if (any(other < 0) || any(other > limit)) { continue; }
            float3 found = float3(
                lumaAt(luma, other, parameters.fieldStep), cb.read(uint2(other)).r, cr.read(uint2(other)).r);
            float difference = dot(fabs(found - own), float3(1));
            float weight = saturate(2.0 - 2.0 * difference / unlikeColour);
            sum += found.yz * weight;
            total += weight;
        }
    }
    float2 calm = sum / total;
    calmCb.write(float4(calm.x), id);
    calmCr.write(float4(calm.y), id);
}

constexpr sampler chromaBilinear(coord::pixel, address::clamp_to_edge, filter::linear);

struct SteadyColourParameters {
    int referenceCount;
    int referenceParity[6];
    float distanceWeight[6];
};

constant float matchedBlock = 0.04;
constant float matchedLuma = 0.05;
constant float samePaint = 12.0 / 255.0;

static inline float2 colourAround(
    texture2d<float, access::sample> cb, texture2d<float, access::sample> cr, float2 pixel)
{
    float2 sum = float2(0);
    for (int corner = 0; corner < 4; corner++) {
        float2 offset = float2(corner & 1, corner >> 1) * 2.0 - 1.0;
        sum += float2(cb.sample(chromaBilinear, pixel + offset).r, cr.sample(chromaBilinear, pixel + offset).r);
    }
    return sum / 4.0;
}

static inline float lumaDifference(
    texture2d<float, access::sample> current, texture2d<float, access::sample> reference,
    float2 lumaPixel, float2 shift)
{
    float sum = 0;
    for (int corner = 0; corner < 4; corner++) {
        float2 position = lumaPixel + float2(corner & 1, corner >> 1) * 4.0 - 2.0;
        sum += fabs(current.sample(chromaBilinear, position).r - reference.sample(chromaBilinear, position + shift).r);
    }
    return sum / 4.0;
}

static inline float realLine(float line, int parity) {
    float distance = line - float(parity);
    distance -= 2.0 * floor(distance / 2.0 + 0.5);
    return 1.0 - fabs(distance);
}

kernel void steadyColour(
    texture2d<float, access::sample> luma [[texture(0)]],
    texture2d<float, access::sample> cb [[texture(1)]],
    texture2d<float, access::sample> cr [[texture(2)]],
    texture2d<float, access::write> steadyCb [[texture(3)]],
    texture2d<float, access::write> steadyCr [[texture(4)]],
    array<texture2d<float, access::sample>, 6> lumas [[texture(5)]],
    array<texture2d<float, access::sample>, 6> cbs [[texture(11)]],
    array<texture2d<float, access::sample>, 6> crs [[texture(17)]],
    array<texture2d<float, access::sample>, 6> vectors [[texture(23)]],
    constant SteadyColourParameters &parameters [[buffer(0)]],
    uint2 id [[thread_position_in_grid]])
{
    float2 pixel = float2(id) + 0.5;
    float2 lumaPixel = pixel * 2.0;
    float2 around = colourAround(cb, cr, pixel);
    float2 sum = float2(cb.read(id).r, cr.read(id).r);
    float total = 1;
    for (int index = 0; index < parameters.referenceCount; index++) {
        float3 motion = motionAt(vectors[index], lumaPixel);
        float2 shifted = pixel + motion.xy / 2.0;
        float2 borrowed = float2(
            cbs[index].sample(chromaBilinear, shifted).r, crs[index].sample(chromaBilinear, shifted).r);
        float2 found = colourAround(cbs[index], crs[index], shifted);
        float difference = dot(fabs(found - around) + fabs(borrowed - around) * 0.5, float2(1));
        float paint = saturate(2.0 - difference / samePaint);
        if (paint <= 0) { continue; }
        float block = motion.z / matchedBlock;
        float local = lumaDifference(luma, lumas[index], lumaPixel, motion.xy) / matchedLuma;
        float real = 0.5 + 0.5 * realLine(shifted.y - 0.5, parameters.referenceParity[index]);
        float weight = paint * exp(-block * block - local * local) * real * parameters.distanceWeight[index];
        sum += weight * borrowed;
        total += weight;
    }
    float2 steady = sum / total;
    steadyCb.write(float4(steady.x), id);
    steadyCr.write(float4(steady.y), id);
}

