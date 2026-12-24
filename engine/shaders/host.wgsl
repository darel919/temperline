// SPDX-License-Identifier: AGPL-3.0-only

@group(0) @binding(0) var guess: texture_2d<f32>;
@group(0) @binding(1) var plane0: texture_2d<f32>;
@group(0) @binding(2) var plane1: texture_2d<f32>;
@group(0) @binding(3) var plane2: texture_2d<f32>;
@group(0) @binding(4) var plane3: texture_2d<f32>;
@group(0) @binding(5) var plane4: texture_2d<f32>;
@group(0) @binding(6) var plane5: texture_2d<f32>;
@group(0) @binding(7) var field0: texture_2d<f32>;
@group(0) @binding(8) var field1: texture_2d<f32>;
@group(0) @binding(9) var field2: texture_2d<f32>;
@group(0) @binding(10) var field3: texture_2d<f32>;
@group(0) @binding(11) var field4: texture_2d<f32>;
@group(0) @binding(12) var field5: texture_2d<f32>;

const STILL_LOW: f32 = 1.5 / 255.0;
const STILL_HIGH: f32 = 4.0 / 255.0;
const LEVEL_SHARE: f32 = 0.25;

struct Lanes {
    x: vec3<i32>,
    lane: i32,
    height: i32,
}

struct Counts {
    opposite: i32,
    same: i32,
    nearest: i32,
}

fn reference_count() -> i32 {
    return i32(params.v[1].y);
}

fn distance_of(index: i32) -> i32 {
    return abs(i32(params.v[2 + index].y));
}

fn counts() -> Counts {
    var found = Counts(0, 0, 0);
    for (var index = 0; index < reference_count(); index++) {
        let distance = distance_of(index);
        found.opposite += distance & 1;
        found.same += 1 - (distance & 1);
        found.nearest += select(0, 1, distance == 1);
    }
    return found;
}

fn decides(found: Counts) -> bool {
    return found.opposite >= 2 && found.same >= 1 && found.nearest >= 1;
}

fn comb_free(value: f32, above: f32, below: f32, spatial: f32, still: f32) -> f32 {
    let threshold = params.v[1].z;
    let excess = max(value - max(above, below), min(above, below) - value);
    let combed = smoothstep(threshold, threshold * 2.0, excess);
    let differs = smoothstep(0.02, 0.08, abs(value - spatial));
    return mix(value, spatial, combed * differs * (1.0 - still));
}

fn three(image: texture_2d<f32>, x: vec3<i32>, y: i32) -> vec3<f32> {
    return vec3<f32>(
        load(image, vec2<i32>(x.x, y)).r,
        load(image, vec2<i32>(x.y, y)).r,
        load(image, vec2<i32>(x.z, y)).r);
}

fn values_of(index: i32, x: vec3<i32>, y: i32) -> vec3<f32> {
    switch index {
        case 0: {
            return three(plane0, x, y);
        }
        case 1: {
            return three(plane1, x, y);
        }
        case 2: {
            return three(plane2, x, y);
        }
        case 3: {
            return three(plane3, x, y);
        }
        case 4: {
            return three(plane4, x, y);
        }
        default: {
            return three(plane5, x, y);
        }
    }
}

fn cell_stillness(at: vec2<i32>, lanes: Lanes, found: Counts) -> vec2<f32> {
    var low = vec3<f32>(1.0);
    var high = vec3<f32>(0.0);
    var woven = 0.0;
    for (var index = 0; index < reference_count(); index++) {
        let distance = distance_of(index);
        if (distance & 1) == 0 {
            continue;
        }
        let value = values_of(index, lanes.x, at.y);
        low = min(low, value);
        high = max(high, value);
        if distance == 1 {
            woven += value.y;
        }
    }
    woven /= f32(found.nearest);
    var motion = high - low;
    if any(motion >= vec3<f32>(STILL_HIGH)) {
        return vec2<f32>(woven, 0.0);
    }
    for (var dy = -1; dy <= 1; dy += 2) {
        let y = at.y + dy;
        if y < 0 || y >= lanes.height {
            continue;
        }
        let known = three(guess, lanes.x, y);
        for (var index = 0; index < reference_count(); index++) {
            if (distance_of(index) & 1) == 0 {
                motion = max(motion, abs(known - values_of(index, lanes.x, y)));
            }
        }
    }
    let around = max(motion.x, max(motion.y, motion.z));
    return vec2<f32>(woven, 1.0 - smoothstep(STILL_LOW, STILL_HIGH, around));
}

fn trust(plane: texture_2d<f32>, at: vec2<i32>, lanes: Lanes, shift: vec2<f32>) -> vec2<f32> {
    var apart = vec3<f32>(0.0);
    var level = 0.0;
    for (var dy = -1; dy <= 1; dy += 2) {
        let known = three(guess, lanes.x, at.y + dy);
        let row = f32(at.y + dy) + 0.5 + shift.y;
        let found = vec3<f32>(
            bilinear(plane, vec2<f32>(f32(lanes.x.x) + 0.5 + shift.x, row)).r,
            bilinear(plane, vec2<f32>(f32(lanes.x.y) + 0.5 + shift.x, row)).r,
            bilinear(plane, vec2<f32>(f32(lanes.x.z) + 0.5 + shift.x, row)).r);
        apart += abs(known - found);
        level += found.y - known.y;
    }
    let error = (apart.x + apart.y + apart.z) / 6.0 / params.v[0].w;
    return vec2<f32>(exp(-error * error), LEVEL_SHARE * level);
}

fn borrowed(plane: texture_2d<f32>, field: texture_2d<f32>, index: i32, at: vec2<i32>, lanes: Lanes, spatial: f32) -> vec2<f32> {
    let reference = params.v[2 + index];
    let missing = 1 - i32(params.v[0].x);
    let shifted = at.y - missing + 4;
    let cell = vec2<i32>((at.x + 4) / 8 - 1, shifted / 8 - 1);
    let blend = vec2<f32>(
        (f32(lanes.lane) + 0.5) / 8.0,
        (f32(shifted % 8) + f32(missing) + 0.5) / 8.0);
    var shifts: array<vec2<f32>, 4>;
    var weights: array<f32, 4>;
    var uniform_shift = true;
    var strongest = 0.0;
    for (var corner = 0; corner < 4; corner++) {
        let found = load(field, cell + vec2<i32>(corner & 1, corner >> 1u)).xyz;
        let matched = found.z / params.v[0].z;
        shifts[corner] = found.xy;
        weights[corner] = realness(f32(missing) + found.y, reference.x) * reference.z * exp(-matched * matched);
        strongest = max(strongest, weights[corner]);
        uniform_shift = uniform_shift && all(found.xy == shifts[0]);
    }
    if strongest <= 0.0 {
        return vec2<f32>(0.0);
    }
    let nearest = select(0, 1, blend.x >= 0.5) + select(0, 2, blend.y >= 0.5);
    let matched = trust(plane, at, lanes, shifts[nearest]);
    let trusted = matched.x;
    let expected = spatial + matched.y;
    let centre = vec2<f32>(at) + 0.5;
    if uniform_shift {
        let upper = mix(weights[0], weights[1], blend.x);
        let lower = mix(weights[2], weights[3], blend.x);
        let weight = mix(upper, lower, blend.y) * trusted;
        return vec2<f32>(weight * (bilinear(plane, centre + shifts[0]).r - expected), weight);
    }
    var sum = vec2<f32>(0.0);
    for (var corner = 0; corner < 4; corner++) {
        if weights[corner] <= 0.0 {
            continue;
        }
        let along = select(1.0 - blend.x, blend.x, (corner & 1) == 1);
        let beside = select(1.0 - blend.y, blend.y, (corner >> 1u) == 1);
        let weight = along * beside * weights[corner] * trusted;
        sum += vec2<f32>(weight * (bilinear(plane, centre + shifts[corner]).r - expected), weight);
    }
    return sum;
}

fn gathered(index: i32, at: vec2<i32>, lanes: Lanes, spatial: f32) -> vec2<f32> {
    switch index {
        case 0: {
            return borrowed(plane0, field0, index, at, lanes, spatial);
        }
        case 1: {
            return borrowed(plane1, field1, index, at, lanes, spatial);
        }
        case 2: {
            return borrowed(plane2, field2, index, at, lanes, spatial);
        }
        case 3: {
            return borrowed(plane3, field3, index, at, lanes, spatial);
        }
        case 4: {
            return borrowed(plane4, field4, index, at, lanes, spatial);
        }
        default: {
            return borrowed(plane5, field5, index, at, lanes, spatial);
        }
    }
}

@fragment
fn cells(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(position.xy);
    let spatial = load(guess, at).r;
    if at.y % 2 == i32(params.v[0].x) {
        return truncated(vec4<f32>(spatial));
    }
    let lane = (at.x + 4) % 8;
    let left = at.x - lane;
    let lanes = Lanes(
        vec3<i32>(left + max(lane - 1, 0), at.x, left + min(lane + 1, 7)),
        lane,
        i32(textureDimensions(guess).y));
    let found = counts();
    var still = vec2<f32>(0.0);
    if decides(found) {
        still = cell_stillness(at, lanes, found);
    }
    if still.y >= 1.0 {
        return truncated(vec4<f32>(still.x));
    }
    var total = vec2<f32>(0.0, params.v[1].x);
    for (var index = 0; index < reference_count(); index++) {
        total += gathered(index, at, lanes, spatial);
    }
    var value = mix(spatial + total.x / total.y, still.x, still.y);
    if at.y > 0 && at.y < lanes.height - 1 {
        let above = load(guess, at - vec2<i32>(0, 1)).r;
        let below = load(guess, at + vec2<i32>(0, 1)).r;
        value = comb_free(value, above, below, spatial, still.y);
    }
    return truncated(vec4<f32>(value));
}

struct Pixel {
    above: f32,
    below: f32,
    spatial: f32,
    sum: f32,
    total: f32,
    woven: f32,
    motion: f32,
    low: f32,
    high: f32,
}

fn gather_chroma(plane: texture_2d<f32>, field: texture_2d<f32>, index: i32, at: vec2<i32>, before: Pixel) -> Pixel {
    var pixel = before;
    let distance = distance_of(index);
    let height = i32(textureDimensions(guess).y);
    if (distance & 1) == 1 {
        let value = load(plane, at).r;
        pixel.low = min(pixel.low, value);
        pixel.high = max(pixel.high, value);
        if distance == 1 {
            pixel.woven += value;
        }
    } else {
        if at.y > 0 && at.y - 1 < height {
            pixel.motion = max(pixel.motion, abs(pixel.above - load(plane, at - vec2<i32>(0, 1)).r));
        }
        if at.y + 1 < height {
            pixel.motion = max(pixel.motion, abs(pixel.below - load(plane, at + vec2<i32>(0, 1)).r));
        }
    }
    let reference = params.v[2 + index];
    let scale = params.v[0].y;
    let centre = vec2<f32>(at) + 0.5;
    let block = vec2<i32>(floor((centre * scale - 4.0) / 8.0 + 0.5));
    let found = load(field, block).xyz;
    let shift = found.xy / scale;
    let matched = found.z / params.v[0].z;
    let share = realness(f32(at.y) + shift.y, reference.x) * reference.z * exp(-matched * matched);
    if share <= 0.0 {
        return pixel;
    }
    let moved = centre + shift;
    let apart = abs(pixel.above - bilinear(plane, moved - vec2<f32>(0.0, 1.0)).r)
        + abs(pixel.below - bilinear(plane, moved + vec2<f32>(0.0, 1.0)).r);
    let error = apart * 0.5 / params.v[0].w;
    let weight = share * exp(-error * error);
    pixel.sum += weight * (bilinear(plane, moved).r - pixel.spatial);
    pixel.total += weight;
    return pixel;
}

fn gathered_chroma(index: i32, at: vec2<i32>, pixel: Pixel) -> Pixel {
    switch index {
        case 0: {
            return gather_chroma(plane0, field0, index, at, pixel);
        }
        case 1: {
            return gather_chroma(plane1, field1, index, at, pixel);
        }
        case 2: {
            return gather_chroma(plane2, field2, index, at, pixel);
        }
        case 3: {
            return gather_chroma(plane3, field3, index, at, pixel);
        }
        case 4: {
            return gather_chroma(plane4, field4, index, at, pixel);
        }
        default: {
            return gather_chroma(plane5, field5, index, at, pixel);
        }
    }
}

@fragment
fn chroma(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(position.xy);
    let spatial = load(guess, at).r;
    if at.y % 2 == i32(params.v[0].x) {
        return truncated(vec4<f32>(spatial));
    }
    let above = load(guess, at - vec2<i32>(0, 1)).r;
    let below = load(guess, at + vec2<i32>(0, 1)).r;
    var pixel = Pixel(above, below, spatial, 0.0, params.v[1].x, 0.0, 0.0, 1.0, 0.0);
    for (var index = 0; index < reference_count(); index++) {
        pixel = gathered_chroma(index, at, pixel);
    }
    let found = counts();
    var woven = 0.0;
    var still = 0.0;
    if decides(found) {
        still = 1.0 - smoothstep(STILL_LOW, STILL_HIGH, max(pixel.motion, pixel.high - pixel.low));
        woven = pixel.woven / f32(found.nearest);
    }
    var value = mix(spatial + pixel.sum / pixel.total, woven, still);
    if at.y > 0 && at.y < i32(textureDimensions(guess).y) - 1 {
        value = comb_free(value, above, below, spatial, still);
    }
    return truncated(vec4<f32>(value));
}
