// SPDX-License-Identifier: AGPL-3.0-only

pub trait ByteSource: Send + Sync {
    fn len(&self) -> u64;

    fn read_at(&self, offset: u64, buffer: &mut [u8]) -> usize;

    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl ByteSource for Vec<u8> {
    fn len(&self) -> u64 {
        self.as_slice().len() as u64
    }

    fn read_at(&self, offset: u64, buffer: &mut [u8]) -> usize {
        let available = usize::try_from(offset)
            .ok()
            .and_then(|start| self.get(start..))
            .unwrap_or_default();
        let count = buffer.len().min(available.len());
        buffer[..count].copy_from_slice(&available[..count]);
        count
    }
}
