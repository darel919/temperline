// SPDX-License-Identifier: AGPL-3.0-only
#pragma once
#include <metal_stdlib>

constexpr metal::sampler bilinear(metal::coord::pixel, metal::address::clamp_to_edge, metal::filter::linear);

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

static inline float realness(float position, int parity) {
    float distance = position - float(parity);
    distance -= 2.0 * metal::floor(distance / 2.0 + 0.5);
    return 1.0 - metal::fabs(distance);
}

struct StillnessCounts {
    int opposite;
    int same;
    int nearest;
};

static inline StillnessCounts stillnessCounts(constant FusionParameters &parameters) {
    StillnessCounts counts = { 0, 0, 0 };
    for (int index = 0; index < parameters.referenceCount; index++) {
        int distance = metal::abs(parameters.referenceDistance[index]);
        counts.opposite += distance & 1;
        counts.same += 1 - (distance & 1);
        counts.nearest += distance == 1;
    }
    return counts;
}

static inline bool decides(StillnessCounts counts) {
    return counts.opposite >= 2 && counts.same >= 1 && counts.nearest >= 1;
}

template <typename T>
static inline T combFree(T value, T above, T below, T spatial, T still, half threshold) {
    T excess = metal::max(value - metal::max(above, below), metal::min(above, below) - value);
    T combing = metal::smoothstep(T(threshold), T(threshold * 2.0h), excess);
    T differs = metal::smoothstep(T(0.02h), T(0.08h), metal::abs(value - spatial));
    return metal::mix(value, spatial, combing * differs * (T(1.0h) - still));
}
