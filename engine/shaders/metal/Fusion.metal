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
    float combThreshold;
    int referenceParity[6];
    float distanceWeight[6];
    int referenceDistance[6];
};

constant half stillLow = 1.5h / 255.0h;
constant half stillHigh = 4.0h / 255.0h;

struct Around {
    half values[6];
};

static inline float2 around(int index) {
    return float2(index / 2 - 1, (index & 1) * 2 - 1);
}

static inline half suppressComb(half value, half above, half below, half spatial, half still, half threshold)
{
    half excess = max(value - max(above, below), min(above, below) - value);
    half combing = smoothstep(threshold, threshold * 2.0h, excess);
    return mix(value, spatial, combing * smoothstep(0.02h, 0.08h, abs(value - spatial)) * (1.0h - still));
}

static inline float realness(float position, int parity) {
    float distance = position - float(parity);
    distance -= 2.0 * floor(distance / 2.0 + 0.5);
    return 1.0 - fabs(distance);
}

template <size_t planes>
static inline void stillness(
    thread const Around (&known)[planes],
    uint height,
    array<texture2d<half, access::sample>, 6 * planes> references,
    constant FusionParameters &parameters,
    float2 pixel,
    thread half2 (&still)[planes])
{
    int opposite = 0;
    int same = 0;
    int nearest = 0;
    for (int index = 0; index < parameters.referenceCount; index++) {
        int distance = abs(parameters.referenceDistance[index]);
        opposite += distance & 1;
        same += 1 - (distance & 1);
        nearest += distance == 1;
    }
    for (size_t plane = 0; plane < planes; plane++) {
        still[plane] = half2(0);
        if (opposite < 2 || same < 1 || nearest < 1) {
            continue;
        }
        half woven = 0;
        half low = 1;
        half high = 0;
        for (int index = 0; index < parameters.referenceCount; index++) {
            int distance = abs(parameters.referenceDistance[index]);
            if ((distance & 1) == 0) {
                continue;
            }
            half value = references[index * planes + plane].sample(bilinear, pixel).r;
            low = min(low, value);
            high = max(high, value);
            if (distance == 1) {
                woven += value;
            }
        }
        half motion = high - low;
        for (int index = 0; index < parameters.referenceCount && motion < stillHigh; index++) {
            if ((abs(parameters.referenceDistance[index]) & 1) == 1) {
                continue;
            }
            for (int near = 0; near < 6; near++) {
                float2 position = pixel + around(near);
                if (position.y < 0 || position.y > float(height)) {
                    continue;
                }
                half other = references[index * planes + plane].sample(bilinear, position).r;
                motion = max(motion, abs(known[plane].values[near] - other));
            }
        }
        still[plane] = half2(woven / half(nearest), 1.0h - smoothstep(stillLow, stillHigh, motion));
    }
}

template <size_t planes>
static inline void fusePlanes(
    array<texture2d<half, access::sample>, planes> guess,
    array<texture2d<half, access::write>, planes> output,
    array<texture2d<half, access::sample>, 6 * planes> references,
    array<texture2d<half, access::read>, 6> vectors,
    constant FusionParameters &parameters,
    uint2 id)
{
    float2 pixel = float2(id) + 0.5;
    half spatial[planes];
    for (size_t plane = 0; plane < planes; plane++) {
        spatial[plane] = guess[plane].read(id).r;
    }
    if (int(id.y & 1) == parameters.parity) {
        for (size_t plane = 0; plane < planes; plane++) {
            output[plane].write(half4(spatial[plane]), id);
        }
        return;
    }
    Around known[planes];
    half sum[planes];
    half weight[planes];
    for (size_t plane = 0; plane < planes; plane++) {
        sum[plane] = spatial[plane] * half(parameters.spatialWeight);
        weight[plane] = parameters.spatialWeight;
        for (int near = 0; near < 6; near++) {
            known[plane].values[near] = guess[plane].sample(bilinear, pixel + around(near)).r;
        }
    }
    float2 lumaPixel = pixel * parameters.planeScale;
    float2 block = (lumaPixel - 4.0) / 8.0;
    int2 first = int2(floor(block));
    float2 blend = block - floor(block);
    for (int index = 0; index < parameters.referenceCount; index++) {
        texture2d<half, access::read> field = vectors[index];
        int2 limit = int2(field.get_width() - 1, field.get_height() - 1);
        float localError[planes];
        bool measured = false;
        for (int corner = 0; corner < 4; corner++) {
            int2 offset = int2(corner & 1, corner >> 1);
            float window = (offset.x ? blend.x : 1.0 - blend.x) * (offset.y ? blend.y : 1.0 - blend.y);
            half4 motion = field.read(uint2(clamp(first + offset, int2(0), limit)));
            float2 shift = float2(motion.xy) / parameters.planeScale;
            float share = window * realness(float(id.y) + shift.y, parameters.referenceParity[index])
                * parameters.distanceWeight[index];
            float matched = float(motion.z) / parameters.blockSigma;
            if (share <= 0 || half(share * exp(-matched * matched)) <= 0.0h) {
                continue;
            }
            if (!measured) {
                measured = true;
                int2 nearest = int2(floor(block + 0.5));
                float2 central = float2(field.read(uint2(clamp(nearest, int2(0), limit))).xy) / parameters.planeScale;
                for (size_t plane = 0; plane < planes; plane++) {
                    half total = 0;
                    for (int near = 0; near < 0; near++) {
                        float2 position = pixel + around(near) + central;
                        half other = references[index * planes + plane].sample(bilinear, position).r;
                        total += abs(known[plane].values[near] - other);
                    }
                    localError[plane] = float(total / 6.0h);
                }
            }
            for (size_t plane = 0; plane < planes; plane++) {
                float local = localError[plane] / parameters.localSigma;
                half value = share * exp(-matched * matched - local * local);
                if (value > 0.0h) {
                    sum[plane] += value * references[index * planes + plane].sample(bilinear, pixel + shift).r;
                    weight[plane] += value;
                }
            }
        }
    }
    uint height = guess[0].get_height();
    half2 still[planes];
    stillness<planes>(known, height, references, parameters, pixel, still);
    for (size_t plane = 0; plane < planes; plane++) {
        half value = mix(sum[plane] / weight[plane], still[plane].x, still[plane].y);
        if (id.y > 0 && id.y < height - 1) {
            value = suppressComb(
                value, known[plane].values[2], known[plane].values[3], spatial[plane], still[plane].y,
                parameters.combThreshold);
        }
        output[plane].write(half4(value, still[plane].y, 0, 0), id);
    }
}

kernel void fuseFields(
    array<texture2d<half, access::sample>, 1> guess [[texture(0)]],
    array<texture2d<half, access::write>, 1> output [[texture(1)]],
    array<texture2d<half, access::sample>, 6> references [[texture(2)]],
    array<texture2d<half, access::read>, 6> vectors [[texture(8)]],
    constant FusionParameters &parameters [[buffer(0)]],
    uint2 id [[thread_position_in_grid]])
{
    fusePlanes<1>(guess, output, references, vectors, parameters, id);
}

kernel void fuseFieldPairs(
    array<texture2d<half, access::sample>, 2> guess [[texture(0)]],
    array<texture2d<half, access::write>, 2> output [[texture(2)]],
    array<texture2d<half, access::sample>, 12> references [[texture(4)]],
    array<texture2d<half, access::read>, 6> vectors [[texture(16)]],
    constant FusionParameters &parameters [[buffer(0)]],
    uint2 id [[thread_position_in_grid]])
{
    fusePlanes<2>(guess, output, references, vectors, parameters, id);
}
