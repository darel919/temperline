// SPDX-License-Identifier: AGPL-3.0-only

use super::{F4, scalar};

const SAMPLES: [[f32; 4]; 4] = [
    [0.25, -1.5, 2.5, 3.499_999_8],
    [-2.5, 0.1, 1.0e-3, 720.5],
    [0.333_333_34, 1.0, -0.5, 8.0],
    [5.0, 4.0, 0.7, 0.9],
];

fn bits(values: [f32; 4]) -> [u32; 4] {
    values.map(f32::to_bits)
}

#[test]
fn lanes_match_scalar_arithmetic_bit_for_bit() {
    for a in SAMPLES {
        for b in SAMPLES {
            let (x, y) = (F4::new(a), F4::new(b));
            let (p, q) = (scalar::F4::new(a), scalar::F4::new(b));
            let pairs = [
                (x + y, p + q),
                (x - y, p - q),
                (x * y, p * q),
                (x / y, p / q),
                (x.min(y), p.min(q)),
                (x.max(y), p.max(q)),
                (x.abs(), p.abs()),
                (x.floor(), p.floor()),
                (x.round(), p.round()),
                (
                    F4::select(F4::either(x.less(y), y.less(F4::splat(0.0))), x, y),
                    scalar::F4::select(
                        scalar::F4::either(p.less(q), q.less(scalar::F4::splat(0.0))),
                        p,
                        q,
                    ),
                ),
                (
                    F4::select(x.less(y), x, y),
                    scalar::F4::select(p.less(q), p, q),
                ),
            ];
            assert_eq!(x.same(y), p.same(q));
            assert_eq!(x.first().to_bits(), p.first().to_bits());
            for (found, expected) in pairs {
                assert_eq!(bits(found.array()), bits(expected.array()));
            }
        }
    }
}

#[test]
fn lanes_move_values_like_scalar_code() {
    let values: [f32; 16] = std::array::from_fn(|index| index as f32 * 0.5);
    let wide = F4::deinterleave(&values).map(F4::array);
    assert_eq!(
        wide,
        scalar::F4::deinterleave(&values).map(scalar::F4::array)
    );
    let turned = F4::transpose(SAMPLES.map(F4::new)).map(F4::array);
    let expected = scalar::F4::transpose(SAMPLES.map(scalar::F4::new)).map(scalar::F4::array);
    assert_eq!(turned, expected);
    let split = F4::unzip(F4::new(SAMPLES[0]), F4::new(SAMPLES[1])).map(F4::array);
    let other = scalar::F4::unzip(scalar::F4::new(SAMPLES[0]), scalar::F4::new(SAMPLES[1]));
    assert_eq!(split, other.map(scalar::F4::array));
    let joined = F4::pairs(&[1.0, 2.0], &[3.0, 4.0]).array();
    let expected = scalar::F4::pairs(&[1.0, 2.0], &[3.0, 4.0]).array();
    assert_eq!(joined, expected);
    let mut stored = [[0.0; 4]; 2];
    F4::load(&SAMPLES[0]).store(&mut stored[0]);
    scalar::F4::load(&SAMPLES[0]).store(&mut stored[1]);
    assert_eq!(stored[0], stored[1]);
}

#[test]
fn neighbour_indices_clamp_like_scalar_code() {
    let extremes = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 2.0e19];
    for values in SAMPLES.into_iter().chain([extremes]) {
        for length in [1, 2, 9, 720] {
            assert_eq!(
                F4::new(values).neighbours(length),
                scalar::F4::new(values).neighbours(length)
            );
        }
    }
}
