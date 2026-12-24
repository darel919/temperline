// SPDX-License-Identifier: AGPL-3.0-only

const CAPACITY: usize = 128;

#[derive(Clone, Copy)]
pub(crate) struct Parameters {
    bytes: [u8; CAPACITY],
    length: usize,
}

impl Parameters {
    pub fn new() -> Self {
        Self {
            bytes: [0; CAPACITY],
            length: 0,
        }
    }

    fn push(mut self, value: [u8; 4]) -> Self {
        if let Some(target) = self.bytes.get_mut(self.length..self.length + 4) {
            target.copy_from_slice(&value);
            self.length += 4;
        }
        self
    }

    pub fn int(self, value: i32) -> Self {
        self.push(value.to_le_bytes())
    }

    pub fn float(self, value: f32) -> Self {
        self.push(value.to_le_bytes())
    }

    pub fn floats(self, values: &[f32]) -> Self {
        values
            .iter()
            .fold(self, |result, &value| result.float(value))
    }

    pub fn ints<const N: usize>(self, values: impl Iterator<Item = i32>) -> Self {
        let mut values = values.fuse();
        (0..N).fold(self, |result, _| result.int(values.next().unwrap_or(0)))
    }

    pub fn slots<const N: usize>(self, values: impl Iterator<Item = f32>) -> Self {
        let mut values = values.fuse();
        (0..N).fold(self, |result, _| result.float(values.next().unwrap_or(0.0)))
    }

    pub fn as_bytes(&self) -> &[u8] {
        self.bytes.get(..self.length).unwrap_or_default()
    }
}
