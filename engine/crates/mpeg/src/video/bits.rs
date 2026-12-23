// SPDX-License-Identifier: AGPL-3.0-only

pub(crate) struct BitReader<'a> {
    bytes: &'a [u8],
    index: usize,
    cache: u64,
    available: u32,
    bits_past_end: usize,
}

impl<'a> BitReader<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        let mut reader = Self {
            bytes,
            index: 0,
            cache: 0,
            available: 0,
            bits_past_end: 0,
        };
        reader.refill();
        reader
    }

    #[inline]
    fn refill(&mut self) {
        let word = self
            .bytes
            .get(self.index..self.index + 4)
            .and_then(|four| <[u8; 4]>::try_from(four).ok());
        if let (Some(word), true) = (word, self.available <= 32) {
            self.cache |= u64::from(u32::from_be_bytes(word)) << (32 - self.available);
            self.available += 32;
            self.index += 4;
            return;
        }
        while self.available <= 56 {
            let next = match self.bytes.get(self.index) {
                Some(&byte) => u64::from(byte),
                None => {
                    self.bits_past_end += 8;
                    0
                }
            };
            self.cache |= next << (56 - self.available);
            self.available += 8;
            self.index += 1;
        }
    }

    pub(crate) fn is_exhausted(&self) -> bool {
        self.bits_past_end > 64
    }

    #[inline]
    pub(crate) fn peek(&self, count: u32) -> u32 {
        (self.cache >> (64 - count)) as u32
    }

    #[inline]
    pub(crate) fn skip(&mut self, count: u32) {
        self.cache <<= count;
        self.available -= count;
        if self.available < 32 {
            self.refill();
        }
    }

    #[inline]
    pub(crate) fn read(&mut self, count: u32) -> u32 {
        if count == 0 {
            return 0;
        }
        let value = self.peek(count);
        self.skip(count);
        value
    }

    #[inline]
    pub(crate) fn flag(&mut self) -> bool {
        self.read(1) == 1
    }
}
