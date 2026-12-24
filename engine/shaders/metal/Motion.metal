// SPDX-License-Identifier: AGPL-3.0-only
#include <metal_stdlib>
using namespace metal;

constexpr sampler bilinear(coord::pixel, address::clamp_to_edge, filter::linear);

struct SearchParameters {
    int mode;
    int integerSteps;
    int fractionalSteps;
    float penalty;
};

constant int samplesPerSide = 8;
constant int sampleColumns = 4;

struct Block {
    half values[32];
};

static inline Block loadBlock(texture2d<half, access::sample> current, float2 origin) {
    Block block;
    for (int row = 0; row < samplesPerSide; row++) {
        for (int column = 0; column < sampleColumns; column++) {
            float2 position = origin + float2(column * 4 + 2 * (row & 1), row * 2) + 0.5;
            block.values[row * sampleColumns + column] = current.sample(bilinear, position).r;
        }
    }
    return block;
}

static inline half blockError(
    thread const Block &block, texture2d<half, access::sample> reference, float2 origin, float2 vector)
{
    half sum = 0;
    for (int row = 0; row < samplesPerSide; row++) {
        for (int column = 0; column < sampleColumns; column++) {
            float2 position = origin + float2(column * 4 + 2 * (row & 1), row * 2) + 0.5 + vector;
            sum += abs(block.values[row * sampleColumns + column] - reference.sample(bilinear, position).r);
        }
    }
    return sum / 32.0h;
}

kernel void searchMotion(
    texture2d<half, access::sample> current [[texture(0)]],
    texture2d<half, access::sample> reference [[texture(1)]],
    texture2d<half, access::read> seeds [[texture(2)]],
    texture2d<half, access::write> vectors [[texture(3)]],
    constant SearchParameters &parameters [[buffer(0)]],
    uint2 id [[thread_position_in_grid]])
{
    float2 origin = float2(id) * 8.0 - 4.0;
    Block block = loadBlock(current, origin);
    float2 predicted = float2(0);
    float2 best = float2(0);
    float bestError = blockError(block, reference, origin, best);
    float matched = bestError;
    float settled = 0.006;
    if (parameters.mode != 0) {
        int2 limit = int2(seeds.get_width() - 1, seeds.get_height() - 1);
        int2 base = parameters.mode == 1 ? int2(id) / 2 : int2(id);
        float scale = parameters.mode == 1 ? 2.0 : 1.0;
        const int2 offsets[5] = { int2(0, 0), int2(-1, 0), int2(1, 0), int2(0, -1), int2(0, 1) };
        predicted = float2(seeds.read(uint2(clamp(base, int2(0), limit))).xy) * scale;
        float2 tried[5];
        for (int index = 0; index < 5; index++) {
            float2 candidate = float2(seeds.read(uint2(clamp(base + offsets[index], int2(0), limit))).xy) * scale;
            if (parameters.mode == 1) { candidate = round(candidate); }
            bool repeated = all(candidate == best);
            for (int earlier = 0; earlier < index; earlier++) { repeated = repeated || all(candidate == tried[earlier]); }
            tried[index] = candidate;
            if (repeated) { continue; }
            float raw = blockError(block, reference, origin, candidate);
            float error = raw + parameters.penalty * length(candidate - predicted);
            if (error < bestError) {
                bestError = error;
                matched = raw;
                best = candidate;
            }
        }
    }
    float step = 1.0;
    float2 previous = best;
    int total = parameters.integerSteps + parameters.fractionalSteps;
    for (int iteration = 0; iteration < total && bestError > settled; iteration++) {
        if (iteration >= parameters.integerSteps) { step *= 0.5; }
        float2 centre = best;
        float2 behind = previous;
        for (int index = 0; index < 4; index++) {
            const float2 ring[8] = {
                float2(-1, 0), float2(1, 0), float2(0, -1), float2(0, 1),
                float2(-1, -1), float2(1, -1), float2(-1, 1), float2(1, 1) };
            float2 candidate = centre + ring[index] * step;
            if (all(candidate == behind)) { continue; }
            float raw = blockError(block, reference, origin, candidate);
            float error = raw + parameters.penalty * length(candidate - predicted);
            if (error < bestError) {
                bestError = error;
                matched = raw;
                best = candidate;
            }
        }
        previous = centre;
        if (all(best == centre) && iteration < parameters.integerSteps - 1) {
            iteration = parameters.integerSteps - 1;
        }
    }
    vectors.write(half4(float4(best, matched, 0)), id);
}
