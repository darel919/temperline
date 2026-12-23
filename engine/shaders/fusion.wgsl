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

fn plane_load(index: i32, at: vec2<i32>) -> f32 {
    switch index {
        case 0: {
            return load(plane0, vec2<i32>(at)).r;
        }
        case 1: {
            return load(plane1, vec2<i32>(at)).r;
        }
        case 2: {
            return load(plane2, vec2<i32>(at)).r;
        }
        case 3: {
            return load(plane3, vec2<i32>(at)).r;
        }
        case 4: {
            return load(plane4, vec2<i32>(at)).r;
        }
        default: {
            return load(plane5, vec2<i32>(at)).r;
        }
    }
}

fn change(index: i32, at: vec2<i32>) -> f32 {
    let height = i32(textureDimensions(guess).y);
    var largest = 0.0;
    for (var dx = -1; dx <= 1; dx++) {
        for (var dy = -1; dy <= 1; dy += 2) {
            let other = at + vec2<i32>(dx, dy);
            if other.y < 0 || other.y >= height {
                continue;
            }
            largest = max(largest, abs(load(guess, other).r - plane_load(index, other)));
        }
    }
    return largest;
}

fn stillness(at: vec2<i32>) -> vec2<f32> {
    var motion = 0.0;
    var woven = 0.0;
    var nearest = 0;
    var opposite = 0;
    var same = 0;
    var low = 1.0;
    var high = 0.0;
    for (var index = 0; index < i32(params.v[1].y); index++) {
        let distance = abs(i32(params.v[2 + index].y));
        if distance % 2 == 1 {
            let value = plane_load(index, at);
            low = min(low, value);
            high = max(high, value);
            opposite++;
            if distance == 1 {
                woven += value;
                nearest++;
            }
            continue;
        }
        same++;
        motion = max(motion, change(index, at));
    }
    if opposite < 2 || same < 1 || nearest < 1 {
        return vec2<f32>(0.0);
    }
    motion = max(motion, high - low);
    return vec2<f32>(woven / f32(nearest), 1.0 - smoothstep(STILL_LOW, STILL_HIGH, motion));
}

fn local_error(plane: texture_2d<f32>, at: vec2<i32>, shift: vec2<f32>) -> f32 {
    let centre = vec2<f32>(at) + 0.5;
    var total = 0.0;
    for (var dx = -1; dx <= 1; dx++) {
        for (var dy = -1; dy <= 1; dy += 2) {
            let known = load(guess, at + vec2<i32>(dx, dy)).r;
            let found = bilinear(plane, centre + vec2<f32>(f32(dx), f32(dy)) + shift).r;
            total += abs(known - found);
        }
    }
    return total / 6.0;
}

fn accumulate(plane: texture_2d<f32>, field: texture_2d<f32>, index: i32, at: vec2<i32>) -> vec2<f32> {
    let scale = params.v[0].y;
    let reference = params.v[2 + index];
    let centre = vec2<f32>(at) + 0.5;
    let block = (centre * scale - 4.0) / 8.0;
    let first = vec2<i32>(floor(block));
    let blend = block - floor(block);
    var sum = vec2<f32>(0.0);
    var local = -1.0;
    for (var corner = 0; corner < 4; corner++) {
        let step = vec2<i32>(corner & 1, corner >> 1u);
        let share_x = select(1.0 - blend.x, blend.x, step.x == 1);
        let share_y = select(1.0 - blend.y, blend.y, step.y == 1);
        let found = load(field, first + step);
        let shift = found.xy / scale;
        let real = realness(centre.y - 0.5 + shift.y, reference.x);
        if share_x * share_y * real * reference.z == 0.0 {
            continue;
        }
        if local < 0.0 {
            let central = vec2<i32>(floor(block + 0.5));
            let middle = load(field, central).xy / scale;
            local = local_error(plane, at, middle) / params.v[0].w;
        }
        let matched = found.z / params.v[0].z;
        let value = share_x * share_y * exp(-matched * matched - local * local) * real * reference.z;
        sum += vec2<f32>(value * bilinear(plane, centre + shift).r, value);
    }
    return sum;
}

fn gathered(index: i32, at: vec2<i32>) -> vec2<f32> {
    switch index {
        case 0: {
            return accumulate(plane0, field0, index, at);
        }
        case 1: {
            return accumulate(plane1, field1, index, at);
        }
        case 2: {
            return accumulate(plane2, field2, index, at);
        }
        case 3: {
            return accumulate(plane3, field3, index, at);
        }
        case 4: {
            return accumulate(plane4, field4, index, at);
        }
        default: {
            return accumulate(plane5, field5, index, at);
        }
    }
}

@fragment
fn fuse(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(position.xy);
    let spatial = load(guess, at).r;
    if at.y % 2 == i32(params.v[0].x) {
        return truncated(vec4<f32>(spatial, spatial, 0.0, 0.0));
    }
    var total = vec2<f32>(spatial * params.v[1].x, params.v[1].x);
    for (var index = 0; index < i32(params.v[1].y); index++) {
        total += gathered(index, at);
    }
    let still = stillness(at);
    return truncated(vec4<f32>(mix(total.x / total.y, still.x, still.y), still.y, 0.0, 0.0));
}
