// SPDX-License-Identifier: AGPL-3.0-only

pub(super) const PADDING: usize = 32;
pub(super) const LEVELS: usize = 4;

#[derive(Default)]
pub(super) struct Level {
    pub width: usize,
    pub height: usize,
    pub pitch: usize,
    pub data: Vec<u8>,
}

impl Level {
    fn resize(&mut self, width: usize, height: usize) {
        (self.width, self.height) = (width, height);
        self.pitch = width + 2 * PADDING;
        self.data.resize(self.pitch * (height + 2 * PADDING), 0);
    }

    pub fn offset(&self, x: i32, y: i32) -> usize {
        (y + PADDING as i32) as usize * self.pitch + (x + PADDING as i32) as usize
    }

    fn row(&self, y: usize) -> &[u8] {
        let start = (y + PADDING) * self.pitch + PADDING;
        &self.data[start..start + self.width]
    }

    fn row_mut(&mut self, y: usize) -> &mut [u8] {
        let start = (y + PADDING) * self.pitch + PADDING;
        &mut self.data[start..start + self.width]
    }

    fn pad(&mut self) {
        let (width, pitch) = (self.width, self.pitch);
        for line in self
            .data
            .chunks_exact_mut(pitch)
            .skip(PADDING)
            .take(self.height)
        {
            let (first, last) = (line[PADDING], line[PADDING + width - 1]);
            line[..PADDING].fill(first);
            line[PADDING + width..].fill(last);
        }
        let first = PADDING * pitch;
        let last = (PADDING + self.height - 1) * pitch;
        for row in 0..PADDING {
            self.data.copy_within(first..first + pitch, row * pitch);
            self.data
                .copy_within(last..last + pitch, last + (row + 1) * pitch);
        }
    }
}

#[derive(Default)]
pub(crate) struct Pyramid {
    pub(super) levels: [Level; LEVELS],
    rows: Vec<u8>,
}

impl Pyramid {
    pub fn build(&mut self, luma: &[u8], width: usize, height: usize, parity: usize) {
        self.rows.resize(width * height, 0);
        deinterlace(luma, width, parity, &mut self.rows);
        let [finest, coarser @ ..] = &mut self.levels;
        finest.resize(width, height);
        smooth(&self.rows, finest);
        finest.pad();
        let mut above = finest;
        for level in coarser {
            level.resize(above.width / 2, above.height / 2);
            downsample(above, level);
            level.pad();
            above = level;
        }
    }
}

fn deinterlace(luma: &[u8], width: usize, parity: usize, target: &mut [u8]) {
    let height = luma.len() / width;
    let line = |y: isize| {
        let y = if y < 0 {
            parity
        } else if y >= height as isize {
            height - 2 + parity
        } else {
            y as usize
        };
        &luma[y * width..(y + 1) * width]
    };
    for (y, out) in target.chunks_exact_mut(width).enumerate() {
        if y % 2 == parity {
            out.copy_from_slice(line(y as isize));
            continue;
        }
        let [a, b, c, d] = [-1, 1, -3, 3].map(|offset| line(y as isize + offset));
        for ((((out, &a), &b), &c), &d) in out.iter_mut().zip(a).zip(b).zip(c).zip(d) {
            let cubic = (9 * (i16::from(a) + i16::from(b)) - i16::from(c) - i16::from(d) + 8) >> 4;
            *out = cubic.clamp(i16::from(a.min(b)), i16::from(a.max(b))) as u8;
        }
    }
}

fn smooth(rows: &[u8], target: &mut Level) {
    let (width, height) = (target.width, target.height);
    let line = |y: usize| &rows[y * width..(y + 1) * width];
    for y in 0..height {
        let (a, b, c) = (
            line(y.saturating_sub(1)),
            line(y),
            line((y + 1).min(height - 1)),
        );
        for (((out, &a), &b), &c) in target.row_mut(y).iter_mut().zip(a).zip(b).zip(c) {
            *out = ((u16::from(a) + 2 * u16::from(b) + u16::from(c) + 2) >> 2) as u8;
        }
    }
}

fn downsample(source: &Level, target: &mut Level) {
    for y in 0..target.height {
        let (top, bottom) = (source.row(2 * y), source.row(2 * y + 1));
        let pairs = top.as_chunks::<2>().0.iter().zip(bottom.as_chunks::<2>().0);
        for (out, (top, bottom)) in target.row_mut(y).iter_mut().zip(pairs) {
            let sum: u16 = top
                .iter()
                .chain(bottom)
                .map(|&value| u16::from(value))
                .sum();
            *out = ((sum + 2) >> 2) as u8;
        }
    }
}
