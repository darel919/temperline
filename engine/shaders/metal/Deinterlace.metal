// SPDX-License-Identifier: AGPL-3.0-only
#include <metal_stdlib>
using namespace metal;

struct FieldParameters {
    int parity;
};

static inline float fetch(texture2d<float, access::read> image, int x, int y) {
    int2 limit = int2(image.get_width() - 1, image.get_height() - 1);
    return image.read(uint2(clamp(int2(x, y), int2(0), limit))).r;
}

static inline int fieldLine(int y, int parity, int height) {
    if (y < 0) { return parity; }
    if (y >= height) { return height - 2 + parity; }
    return y;
}

kernel void spatialGuessLuma(
    texture2d<float, access::read> woven [[texture(0)]],
    texture2d<float, access::write> guess [[texture(1)]],
    constant FieldParameters &parameters [[buffer(0)]],
    uint2 id [[thread_position_in_grid]])
{
    int x = id.x;
    int y = id.y;
    int height = guess.get_height();
    if ((y & 1) == parameters.parity) {
        guess.write(float4(fetch(woven, x, y)), id);
        return;
    }
    int above = fieldLine(y - 1, parameters.parity, height);
    int below = fieldLine(y + 1, parameters.parity, height);
    int above3 = fieldLine(y - 3, parameters.parity, height);
    int below3 = fieldLine(y + 3, parameters.parity, height);
    float upperRow[11];
    float lowerRow[11];
    for (int column = 0; column < 11; column++) {
        upperRow[column] = fetch(woven, x + column - 5, above);
        lowerRow[column] = fetch(woven, x + column - 5, below);
    }
    float bestScore = INFINITY;
    int best = 0;
    for (int shift = -3; shift <= 3; shift++) {
        float score = 0;
        for (int offset = -2; offset <= 2; offset++) {
            score += fabs(upperRow[5 + offset + shift] - lowerRow[5 + offset - shift]);
        }
        score += float(abs(shift)) * 0.018;
        if (score < bestScore) {
            bestScore = score;
            best = shift;
        }
    }
    float upper = upperRow[5];
    float lower = lowerRow[5];
    float first = upperRow[5 + best];
    float second = lowerRow[5 - best];
    float near = first + second;
    float far = fetch(woven, x + 3 * best, above3) + fetch(woven, x - 3 * best, below3);
    float value = (9.0 * near - far) / 16.0;
    float low = min(min(upper, lower), min(first, second));
    float high = max(max(upper, lower), max(first, second));
    guess.write(float4(clamp(value, low, high)), id);
}

kernel void spatialGuessChroma(
    texture2d<float, access::read> woven [[texture(0)]],
    texture2d<float, access::write> guess [[texture(1)]],
    constant FieldParameters &parameters [[buffer(0)]],
    uint2 id [[thread_position_in_grid]])
{
    int x = id.x;
    int y = id.y;
    int height = guess.get_height();
    if ((y & 1) == parameters.parity) {
        guess.write(float4(fetch(woven, x, y)), id);
        return;
    }
    float upper = fetch(woven, x, fieldLine(y - 1, parameters.parity, height));
    float lower = fetch(woven, x, fieldLine(y + 1, parameters.parity, height));
    float upper3 = fetch(woven, x, fieldLine(y - 3, parameters.parity, height));
    float lower3 = fetch(woven, x, fieldLine(y + 3, parameters.parity, height));
    float value = (9.0 * (upper + lower) - upper3 - lower3) / 16.0;
    guess.write(float4(clamp(value, min(upper, lower), max(upper, lower))), id);
}

kernel void smoothVertical(
    texture2d<float, access::read> source [[texture(0)]],
    texture2d<float, access::write> target [[texture(1)]],
    uint2 id [[thread_position_in_grid]])
{
    int x = id.x;
    int y = id.y;
    float centre = fetch(source, x, y) * 2.0;
    float value = (centre + fetch(source, x, y - 1) + fetch(source, x, y + 1)) * 0.25;
    target.write(float4(value), id);
}

kernel void downsample(
    texture2d<float, access::read> source [[texture(0)]],
    texture2d<float, access::write> target [[texture(1)]],
    uint2 id [[thread_position_in_grid]])
{
    int x = id.x * 2;
    int y = id.y * 2;
    float sum = fetch(source, x, y) + fetch(source, x + 1, y) + fetch(source, x, y + 1) + fetch(source, x + 1, y + 1);
    target.write(float4(sum * 0.25), id);
}
