// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::Rational;

pub(crate) fn put_time(bytes: &mut Vec<u8>, time: Rational) {
    bytes.extend(time.numerator().to_le_bytes());
    bytes.extend(time.denominator().to_le_bytes());
}

pub(crate) fn put_slice(bytes: &mut Vec<u8>, slice: &[u8]) {
    bytes.extend((slice.len() as u32).to_le_bytes());
    bytes.extend_from_slice(slice);
}

pub(crate) struct Reader<'a>(pub(crate) &'a [u8]);

impl<'a> Reader<'a> {
    pub(crate) fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let (head, tail) = self.0.split_at_checked(length)?;
        self.0 = tail;
        Some(head)
    }

    pub(crate) fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    pub(crate) fn slice(&mut self) -> Option<&'a [u8]> {
        let length = u32::from_le_bytes(self.array()?);
        self.take(length as usize)
    }

    pub(crate) fn time(&mut self) -> Option<Rational> {
        let numerator = i64::from_le_bytes(self.array()?);
        let denominator = i64::from_le_bytes(self.array()?);
        (denominator > 0).then(|| Rational::new(numerator, denominator))
    }
}
