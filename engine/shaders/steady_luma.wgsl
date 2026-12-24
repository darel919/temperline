// SPDX-License-Identifier: AGPL-3.0-only

@group(0) @binding(0) var luma: texture_2d<f32>;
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

fn patch_at(image: texture_2d<f32>, at: vec2<f32>) -> vec4<f32> {
    return vec4<f32>(
        bilinear(image, at + vec2<f32>(-1.0, -0.5)).r,
        bilinear(image, at + vec2<f32>(0.5, -1.0)).r,
        bilinear(image, at + vec2<f32>(1.0, 0.5)).r,
        bilinear(image, at + vec2<f32>(-0.5, 1.0)).r);
}

fn gathered(plane: texture_2d<f32>, field: texture_2d<f32>, index: i32, at: vec2<f32>, centre: f32, around: vec4<f32>) -> vec2<f32> {
    let motion = motion_at(field, at);
    let moved = at + motion.xy;
    let shape = dot(abs(patch_at(plane, moved) - around), vec4<f32>(0.25));
    let value = bilinear(plane, moved).r;
    let distance = vec3<f32>(shape, value - centre, motion.z) / params.v[0].yzw;
    let weight = params.v[1 + index].x * exp(-dot(distance, distance));
    return vec2<f32>(weight * value, weight);
}

fn gathered_from(index: i32, at: vec2<f32>, centre: f32, around: vec4<f32>) -> vec2<f32> {
    switch index {
        case 0: {
            return gathered(plane0, field0, index, at, centre, around);
        }
        case 1: {
            return gathered(plane1, field1, index, at, centre, around);
        }
        case 2: {
            return gathered(plane2, field2, index, at, centre, around);
        }
        case 3: {
            return gathered(plane3, field3, index, at, centre, around);
        }
        case 4: {
            return gathered(plane4, field4, index, at, centre, around);
        }
        default: {
            return gathered(plane5, field5, index, at, centre, around);
        }
    }
}

@fragment
fn steady_luma(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let centre = load(luma, vec2<i32>(position.xy)).r;
    let around = patch_at(luma, position.xy);
    var total = vec2<f32>(centre, 1.0);
    for (var index = 0; index < i32(params.v[0].x); index++) {
        total += gathered_from(index, position.xy, centre, around);
    }
    return truncated(vec4<f32>(total.x / total.y));
}
