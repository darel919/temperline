// SPDX-License-Identifier: AGPL-3.0-only
#include <metal_stdlib>
#include "BlockMotion.h"
using namespace metal;

constexpr sampler linearPixels(coord::pixel, address::clamp_to_edge, filter::linear);

constant float agreement = 8.0 / 255.0;
constant float blockAgreement = 9.0 / 255.0;
constant float outlierTolerance = 2.5;
constant float correctionStep = 1.0;
constant float caution = 0.5;
constant float overshoot = 0.1;

struct ResidualParameters {
    int parity;
    int moving;
    float factorX;
    float factorY;
};

kernel void detailResidual(
    texture2d<float, access::sample> estimate [[texture(0)]],
    texture2d<float, access::read> field [[texture(1)]],
    texture2d<float, access::sample> vectors [[texture(2)]],
    texture2d<float, access::write> residual [[texture(3)]],
    constant ResidualParameters &parameters [[buffer(0)]],
    uint2 id [[thread_position_in_grid]])
{
    uint line = id.y * 2 + parameters.parity;
    float2 recorded = float2(id.x, line) + 0.5;
    float2 position = recorded;
    float error = 0;
    if (parameters.moving != 0) {
        for (int step = 0; step < 2; step++) {
            float3 motion = motionAt(vectors, position);
            position = recorded - motion.xy;
            error = motion.z;
        }
    }
    if (any(position < 0.0) || position.x > float(field.get_width()) || position.y > float(field.get_height())) {
        residual.write(float4(0), id);
        return;
    }
    float2 factor = float2(parameters.factorX, parameters.factorY);
    float2 spread = sqrt(max(factor * factor - 1.0, 0.0));
    float expected = 0;
    for (int row = -1; row <= 1; row++) {
        for (int column = -1; column <= 1; column++) {
            expected += estimate.sample(linearPixels, position * factor + float2(column, row) / 3.0 * spread).r;
        }
    }
    float block = error / blockAgreement;
    float difference = field.read(uint2(id.x, line)).r - expected / 9.0;
    residual.write(float4(difference, exp(-block * block), 0, 0), id);
}

kernel void detailTrust(
    texture2d<float, access::read> residual [[texture(0)]],
    texture2d<float, access::write> trusted [[texture(1)]],
    uint2 id [[thread_position_in_grid]])
{
    int2 limit = int2(residual.get_width() - 1, residual.get_height() - 1);
    float2 own = residual.read(id).rg;
    float around = own.r;
    const int2 offsets[4] = { int2(-1, 0), int2(1, 0), int2(0, -1), int2(0, 1) };
    for (int index = 0; index < 4; index++) {
        around += residual.read(uint2(clamp(int2(id) + offsets[index], int2(0), limit))).r;
    }
    float mismatch = around / 5.0 / agreement;
    float outlier = own.r / (agreement * outlierTolerance);
    trusted.write(float4(own.r, own.g * exp(-mismatch * mismatch - outlier * outlier), 0, 0), id);
}

struct CorrectParameters {
    int observations;
    int parity[7];
    float factorX;
    float factorY;
};

kernel void detailCorrect(
    texture2d<float, access::read> estimate [[texture(0)]],
    texture2d<float, access::write> corrected [[texture(1)]],
    array<texture2d<float, access::sample>, 7> residuals [[texture(2)]],
    array<texture2d<float, access::sample>, 6> vectors [[texture(9)]],
    constant CorrectParameters &parameters [[buffer(0)]],
    uint2 id [[thread_position_in_grid]])
{
    float2 source = (float2(id) + 0.5) / float2(parameters.factorX, parameters.factorY);
    float sum = 0;
    float total = caution;
    for (int index = 0; index < parameters.observations; index++) {
        float2 position = source;
        if (index > 0) { position += motionAt(vectors[index - 1], source).xy; }
        float first = float(parameters.parity[index]) + 0.5;
        float row = round((position.y - first) / 2.0);
        float closeness = 1.0 - fabs(position.y - (row * 2.0 + first));
        if (closeness <= 0 || row < 0 || row >= float(residuals[index].get_height())) { continue; }
        if (position.x < 0 || position.x > float(residuals[index].get_width())) { continue; }
        float2 found = residuals[index].sample(linearPixels, float2(position.x, row + 0.5)).rg;
        float weight = closeness * found.g;
        sum += weight * found.r;
        total += weight;
    }
    corrected.write(float4(estimate.read(id).r + correctionStep * sum / total), id);
}

kernel void detailRange(
    texture2d<float, access::read> initial [[texture(0)]],
    texture2d<float, access::write> range [[texture(1)]],
    uint2 id [[thread_position_in_grid]])
{
    int last = initial.get_width() - 1;
    float low = 1;
    float high = 0;
    for (int column = -2; column <= 2; column++) {
        float value = initial.read(uint2(clamp(int(id.x) + column, 0, last), id.y)).r;
        low = min(low, value);
        high = max(high, value);
    }
    range.write(float4(low, high, 0, 0), id);
}

kernel void detailLimit(
    texture2d<float, access::read> estimate [[texture(0)]],
    texture2d<float, access::read> range [[texture(1)]],
    texture2d<float, access::write> limited [[texture(2)]],
    uint2 id [[thread_position_in_grid]])
{
    int last = range.get_height() - 1;
    float low = 1;
    float high = 0;
    for (int row = -2; row <= 2; row++) {
        float2 found = range.read(uint2(id.x, clamp(int(id.y) + row, 0, last))).rg;
        low = min(low, found.x);
        high = max(high, found.y);
    }
    float slack = (high - low) * overshoot;
    limited.write(float4(clamp(estimate.read(id).r, low - slack, high + slack)), id);
}
