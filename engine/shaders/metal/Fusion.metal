// SPDX-License-Identifier: AGPL-3.0-only
#include <metal_stdlib>
using namespace metal;

constexpr sampler bilinear(coord::pixel, address::clamp_to_edge, filter::linear);

struct FusionParameters {
    int parity;
    int referenceCount;
    float planeScale;
    float blockSigma;
    float localSigma;
    float spatialWeight;
    int referenceParity[6];
    float distanceWeight[6];
    int referenceDistance[6];
};

constant float stillLow = 1.5 / 255.0;
constant float stillHigh = 4.0 / 255.0;

struct Around {
    float values[6];
};

static inline float2 around(int index) {
    return float2(index / 2 - 1, (index & 1) * 2 - 1);
}

static inline float2 stillness(
    thread const Around &known,
    uint height,
    array<texture2d<float, access::sample>, 6> references,
    constant FusionParameters &parameters,
    float2 pixel)
{
    float motion = 0;
    float woven = 0;
    int nearest = 0;
    int opposite = 0;
    int same = 0;
    float low = 1;
    float high = 0;
    for (int index = 0; index < parameters.referenceCount; index++) {
        texture2d<float, access::sample> reference = references[index];
        int distance = abs(parameters.referenceDistance[index]);
        if ((distance & 1) == 1) {
            float value = reference.sample(bilinear, pixel).r;
            low = min(low, value);
            high = max(high, value);
            opposite++;
            if (distance == 1) {
                woven += value;
                nearest++;
            }
            continue;
        }
        same++;
        for (int near = 0; near < 6; near++) {
            float2 position = pixel + around(near);
            if (position.y < 0 || position.y > float(height)) {
                continue;
            }
            motion = max(motion, fabs(known.values[near] - reference.sample(bilinear, position).r));
        }
    }
    if (opposite < 2 || same < 1 || nearest < 1) {
        return float2(0);
    }
    motion = max(motion, high - low);
    return float2(woven / float(nearest), 1.0 - smoothstep(stillLow, stillHigh, motion));
}

static inline float realness(float position, int parity) {
    float distance = position - float(parity);
    distance -= 2.0 * floor(distance / 2.0 + 0.5);
    return 1.0 - fabs(distance);
}

kernel void fuseFields(
    texture2d<float, access::sample> guess [[texture(0)]],
    texture2d<float, access::write> output [[texture(1)]],
    array<texture2d<float, access::sample>, 6> references [[texture(2)]],
    array<texture2d<float, access::read>, 6> vectors [[texture(8)]],
    constant FusionParameters &parameters [[buffer(0)]],
    uint2 id [[thread_position_in_grid]])
{
    float2 pixel = float2(id) + 0.5;
    float spatial = guess.read(id).r;
    if (int(id.y & 1) == parameters.parity) {
        output.write(float4(spatial), id);
        return;
    }
    float sum = spatial * parameters.spatialWeight;
    float weight = parameters.spatialWeight;
    float2 lumaPixel = pixel * parameters.planeScale;
    float2 block = (lumaPixel - 4.0) / 8.0;
    int2 first = int2(floor(block));
    float2 blend = block - floor(block);
    Around known;
    for (int near = 0; near < 6; near++) {
        known.values[near] = guess.sample(bilinear, pixel + around(near)).r;
    }
    for (int index = 0; index < parameters.referenceCount; index++) {
        texture2d<float, access::read> field = vectors[index];
        texture2d<float, access::sample> reference = references[index];
        int2 limit = int2(field.get_width() - 1, field.get_height() - 1);
        float localError = -1;
        for (int corner = 0; corner < 4; corner++) {
            int2 offset = int2(corner & 1, corner >> 1);
            float window = (offset.x ? blend.x : 1.0 - blend.x) * (offset.y ? blend.y : 1.0 - blend.y);
            float4 motion = field.read(uint2(clamp(first + offset, int2(0), limit)));
            float2 shift = motion.xy / parameters.planeScale;
            if (localError < 0) {
                int2 nearest = int2(floor(block + 0.5));
                float2 central = field.read(uint2(clamp(nearest, int2(0), limit))).xy / parameters.planeScale;
                float total = 0;
                for (int near = 0; near < 6; near++) {
                    float2 position = pixel + around(near);
                    total += fabs(known.values[near] - reference.sample(bilinear, position + central).r);
                }
                localError = total / 6.0;
            }
            float matched = motion.z / parameters.blockSigma;
            float local = localError / parameters.localSigma;
            float value = window * exp(-matched * matched - local * local)
                * realness(float(id.y) + shift.y, parameters.referenceParity[index])
                * parameters.distanceWeight[index];
            sum += value * reference.sample(bilinear, pixel + shift).r;
            weight += value;
        }
    }
    float2 still = stillness(known, guess.get_height(), references, parameters, pixel);
    output.write(float4(mix(sum / weight, still.x, still.y), still.y, 0, 0), id);
}

struct FinishParameters {
    int parity;
    float combThreshold;
};

kernel void combCheck(
    texture2d<float, access::read> fused [[texture(0)]],
    texture2d<float, access::read> guess [[texture(1)]],
    texture2d<float, access::write> output [[texture(2)]],
    constant FinishParameters &parameters [[buffer(0)]],
    uint2 id [[thread_position_in_grid]])
{
    float2 sampled = fused.read(id).rg;
    float value = sampled.r;
    int y = id.y;
    int height = output.get_height();
    if ((y & 1) != parameters.parity && y > 0 && y < height - 1) {
        float above = fused.read(uint2(id.x, id.y - 1)).r;
        float below = fused.read(uint2(id.x, id.y + 1)).r;
        float excess = max(value - max(above, below), min(above, below) - value);
        float mix_ = smoothstep(parameters.combThreshold, parameters.combThreshold * 2.0, excess);
        float spatial = guess.read(id).r;
        value = mix(value, spatial, mix_ * smoothstep(0.02, 0.08, fabs(value - spatial)) * (1.0 - sampled.g));
    }
    output.write(float4(value), id);
}
