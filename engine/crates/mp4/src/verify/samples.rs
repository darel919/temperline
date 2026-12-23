// SPDX-License-Identifier: AGPL-3.0-only

use super::VerifyError;
use super::boxes::{be32, be64, child};

const MAXIMUM_LISTED_SAMPLES: u32 = 1 << 26;

fn words(data: &[u8], from: usize, count: u32, stride: usize) -> impl Iterator<Item = usize> {
    let available = data.len().saturating_sub(from) / stride;
    let count = available.min(usize::try_from(count).unwrap_or(usize::MAX));
    (0..count).map(move |index| from + index * stride)
}

fn sizes(table: &[u8]) -> Option<(u32, u32, &[u8])> {
    let stsz = child(table, &[b"stsz"])?;
    Some((be32(stsz, 4)?, be32(stsz, 8)?, stsz))
}

fn timed_samples(table: &[u8]) -> Option<u64> {
    let stts = child(table, &[b"stts"])?;
    let count = be32(stts, 4)?;
    words(stts, 8, count, 8).try_fold(0u64, |total, at| {
        total.checked_add(u64::from(be32(stts, at)?))
    })
}

fn chunk_offsets(table: &[u8]) -> Option<Vec<u64>> {
    if let Some(stco) = child(table, &[b"stco"]) {
        let count = be32(stco, 4)?;
        return words(stco, 8, count, 4)
            .map(|at| be32(stco, at).map(u64::from))
            .collect();
    }
    let co64 = child(table, &[b"co64"])?;
    let count = be32(co64, 4)?;
    words(co64, 8, count, 8).map(|at| be64(co64, at)).collect()
}

fn chunks_fit(table: &[u8], uniform: u32, stsz: &[u8], total: u32, length: u64) -> Option<bool> {
    let offsets = chunk_offsets(table)?;
    let stsc = child(table, &[b"stsc"])?;
    let entries = be32(stsc, 4)?;
    let mut runs = words(stsc, 8, entries, 12)
        .map(|at| Some((be32(stsc, at)?, be32(stsc, at + 4)?)))
        .peekable();
    let (mut per_chunk, mut sample) = (0, 0u32);
    for (number, &offset) in (1u32..).zip(&offsets) {
        while let Some(&Some((first, samples))) = runs.peek() {
            if first > number {
                break;
            }
            per_chunk = samples;
            runs.next();
        }
        let next = sample
            .checked_add(per_chunk)
            .filter(|&next| next <= total)?;
        let bytes = match uniform {
            0 => (sample..next).try_fold(0u64, |sum, index| {
                sum.checked_add(u64::from(be32(
                    stsz,
                    12 + usize::try_from(index).ok()? * 4,
                )?))
            })?,
            size => u64::from(size) * u64::from(per_chunk),
        };
        if offset.checked_add(bytes)? > length {
            return Some(false);
        }
        sample = next;
    }
    Some(sample == total)
}

pub(crate) fn count(table: &[u8], length: u64) -> Result<u64, VerifyError> {
    let (uniform, total, stsz) = sizes(table).ok_or(VerifyError("sample sizes"))?;
    let plausible = match uniform {
        0 => total <= MAXIMUM_LISTED_SAMPLES,
        size => u64::from(total) * u64::from(size) <= length,
    };
    if !plausible || timed_samples(table) != Some(u64::from(total)) {
        return Err(VerifyError("sample count"));
    }
    if chunks_fit(table, uniform, stsz, total, length) != Some(true) {
        return Err(VerifyError("sample data"));
    }
    Ok(u64::from(total))
}
