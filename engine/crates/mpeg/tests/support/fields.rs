// SPDX-License-Identifier: AGPL-3.0-only

const WIDTH_MACROBLOCKS: i32 = 45;
const FIELD_ROWS: i32 = 18;
const MAGNITUDES: [&str; 5] = ["1", "01", "001", "0001", "000011"];

#[derive(Default)]
struct Bits {
    bytes: Vec<u8>,
    used: u32,
}

impl Bits {
    fn put(&mut self, value: u32, count: u32) {
        for shift in (0..count).rev() {
            if self.used.is_multiple_of(8) {
                self.bytes.push(0);
            }
            let last = self.bytes.len() - 1;
            self.bytes[last] |= ((value >> shift & 1) as u8) << (7 - self.used % 8);
            self.used += 1;
        }
    }

    fn code(&mut self, code: &str) {
        for bit in code.bytes() {
            self.put(u32::from(bit == b'1'), 1);
        }
    }

    fn start(&mut self, code: u8) {
        self.used = self.used.next_multiple_of(8);
        self.bytes.extend_from_slice(&[0, 0, 1, code]);
        self.used += 32;
    }
}

pub struct Random(pub u64);

impl Random {
    pub fn below(&mut self, limit: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % limit.max(1)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Coding {
    Intra,
    Predicted,
    Bidirectional,
}

fn sequence(bits: &mut Bits) {
    bits.start(0xB3);
    for (value, count) in [
        (720, 12),
        (576, 12),
        (2, 4),
        (3, 4),
        (20000, 18),
        (1, 1),
        (112, 10),
        (0, 3),
    ] {
        bits.put(value, count);
    }
    bits.start(0xB5);
    for (value, count) in [
        (1, 4),
        (0x48, 8),
        (0, 1),
        (1, 2),
        (0, 4),
        (0, 12),
        (1, 1),
        (0, 8),
        (0, 8),
    ] {
        bits.put(value, count);
    }
    bits.start(0xB8);
    for (value, count) in [(0x1000, 25), (1, 1), (0, 6)] {
        bits.put(value, count);
    }
}

fn picture(bits: &mut Bits, coding: Coding, temporal: u32, parity: u32) {
    bits.start(0x00);
    bits.put(temporal, 10);
    bits.put(
        match coding {
            Coding::Intra => 1,
            Coding::Predicted => 2,
            Coding::Bidirectional => 3,
        },
        3,
    );
    bits.put(0xFFFF, 16);
    if coding != Coding::Intra {
        bits.put(0x7, 4);
    }
    if coding == Coding::Bidirectional {
        bits.put(0x7, 4);
    }
    bits.put(0, 1);
    bits.start(0xB5);
    bits.put(8, 4);
    for _ in 0..4 {
        bits.put(2, 4);
    }
    for (value, count) in [(0, 2), (parity + 1, 2), (0, 8), (0, 2)] {
        bits.put(value, count);
    }
}

fn intra_macroblock(bits: &mut Bits, predictors: &mut [i32; 3], random: &mut Random) {
    bits.code("1");
    for block in 0..6 {
        let component = if block < 4 { 0 } else { block - 3 };
        let value = 60 + random.below(136) as i32;
        let difference = value - predictors[component];
        predictors[component] = value;
        let size = 32 - difference.unsigned_abs().leading_zeros();
        let luma = [
            "100", "00", "01", "101", "110", "1110", "11110", "111110", "1111110",
        ];
        let chroma = [
            "00", "01", "10", "110", "1110", "11110", "111110", "1111110", "11111110",
        ];
        bits.code(if component == 0 {
            luma[size as usize]
        } else {
            chroma[size as usize]
        });
        let raw = if difference < 0 {
            difference + (1 << size) - 1
        } else {
            difference
        };
        bits.put(raw as u32, size);
        for _ in 0..random.below(4) {
            bits.code("11");
            bits.put(random.below(2) as u32, 1);
        }
        bits.code("10");
    }
}

fn component(bits: &mut Bits, predictor: &mut i32, target: i32) {
    let delta = target - *predictor;
    *predictor = target;
    if delta == 0 {
        bits.code("1");
        return;
    }
    let remainder = delta.unsigned_abs() - 1;
    bits.code(MAGNITUDES[(remainder >> 1) as usize + 1]);
    bits.put(u32::from(delta < 0), 1);
    bits.put(remainder & 1, 1);
}

fn target(position: i32, limit: i32, random: &mut Random) -> i32 {
    if position == 0 {
        random.below(4) as i32
    } else if position == limit - 1 {
        -(random.below(4) as i32)
    } else {
        random.below(7) as i32 - 3
    }
}

struct Place {
    column: i32,
    row: i32,
    only_first_field: bool,
}

impl Place {
    fn interior(&self) -> bool {
        (1..WIDTH_MACROBLOCKS - 1).contains(&self.column) && (1..FIELD_ROWS - 1).contains(&self.row)
    }

    fn field_select(&self, random: &mut Random) -> u32 {
        if self.only_first_field {
            0
        } else {
            random.below(2) as u32
        }
    }
}

fn vector(bits: &mut Bits, predictor: &mut [i32; 2], place: &Place, random: &mut Random) {
    component(
        bits,
        &mut predictor[0],
        target(place.column, WIDTH_MACROBLOCKS, random),
    );
    component(
        bits,
        &mut predictor[1],
        target(place.row, FIELD_ROWS, random),
    );
}

fn predicted_macroblock(
    bits: &mut Bits,
    predictors: &mut [[i32; 2]; 4],
    place: &Place,
    random: &mut Random,
) {
    bits.code("001");
    let dual_prime_allowed = place.interior() && !place.only_first_field;
    let motion = 1 + random.below(if dual_prime_allowed { 3 } else { 2 });
    bits.put(motion as u32, 2);
    match motion {
        1 => {
            bits.put(place.field_select(random), 1);
            vector(bits, &mut predictors[0], place, random);
            predictors[2] = predictors[0];
        }
        2 => {
            for slot in [0, 2] {
                bits.put(place.field_select(random), 1);
                vector(bits, &mut predictors[slot], place, random);
            }
        }
        _ => {
            let delta = ["0", "10", "11"];
            component(bits, &mut predictors[0][0], random.below(5) as i32 - 2);
            bits.code(delta[random.below(3) as usize]);
            component(bits, &mut predictors[0][1], random.below(5) as i32 - 2);
            bits.code(delta[random.below(3) as usize]);
            predictors[2] = predictors[0];
        }
    }
}

fn bidirectional_macroblock(
    bits: &mut Bits,
    predictors: &mut [[i32; 2]; 4],
    place: &Place,
    random: &mut Random,
) {
    bits.code("10");
    bits.put(1, 2);
    for direction in [0, 1] {
        bits.put(random.below(2) as u32, 1);
        vector(bits, &mut predictors[direction], place, random);
        predictors[2 + direction] = predictors[direction];
    }
}

fn slice(bits: &mut Bits, coding: Coding, row: i32, only_first_field: bool, random: &mut Random) {
    bits.start(row as u8 + 1);
    bits.put(8, 5);
    bits.put(0, 1);
    let mut dc = [128; 3];
    let mut motion = [[0; 2]; 4];
    let mut column = 0;
    while column < WIDTH_MACROBLOCKS {
        let place = Place {
            column,
            row,
            only_first_field,
        };
        let skip = coding != Coding::Intra
            && !only_first_field
            && column > 2
            && place.interior()
            && column < WIDTH_MACROBLOCKS - 2
            && random.below(6) == 0;
        if skip {
            column += 1;
            bits.code("011");
            if coding == Coding::Predicted {
                motion = [[0; 2]; 4];
            }
        } else {
            bits.code("1");
        }
        let place = Place {
            column,
            row,
            only_first_field,
        };
        match coding {
            Coding::Intra => intra_macroblock(bits, &mut dc, random),
            Coding::Predicted => predicted_macroblock(bits, &mut motion, &place, random),
            Coding::Bidirectional => bidirectional_macroblock(bits, &mut motion, &place, random),
        }
        column += 1;
    }
}

fn field_pair(bits: &mut Bits, codings: [Coding; 2], temporal: u32, random: &mut Random) {
    for (parity, coding) in codings.into_iter().enumerate() {
        picture(bits, coding, temporal, parity as u32);
        let only_first_field = codings[0] == Coding::Intra && parity == 1;
        for row in 0..FIELD_ROWS {
            slice(bits, coding, row, only_first_field, random);
        }
    }
}

pub fn elementary_stream(groups: u32, seed: u64) -> Vec<u8> {
    let mut bits = Bits::default();
    let mut random = Random(seed | 1);
    for _ in 0..groups {
        sequence(&mut bits);
        field_pair(
            &mut bits,
            [Coding::Intra, Coding::Predicted],
            0,
            &mut random,
        );
        for anchor in 1..6 {
            field_pair(&mut bits, [Coding::Predicted; 2], anchor * 2, &mut random);
            field_pair(
                &mut bits,
                [Coding::Bidirectional; 2],
                anchor * 2 - 1,
                &mut random,
            );
        }
    }
    bits.start(0xB7);
    bits.bytes
}

pub fn program_stream(elementary: &[u8]) -> Vec<u8> {
    let mut stream = Vec::new();
    for chunk in elementary.chunks(2000) {
        stream.extend_from_slice(&[0, 0, 1, 0xE0]);
        stream.extend_from_slice(&(chunk.len() as u16 + 3).to_be_bytes());
        stream.extend_from_slice(&[0x80, 0, 0]);
        stream.extend_from_slice(chunk);
    }
    stream
}
