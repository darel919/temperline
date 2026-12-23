// SPDX-License-Identifier: AGPL-3.0-only

pub(crate) fn be16(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(
        data.get(at..at.checked_add(2)?)?.try_into().ok()?,
    ))
}

pub(crate) fn be32(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(
        data.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}

pub(crate) fn be64(data: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_be_bytes(
        data.get(at..at.checked_add(8)?)?.try_into().ok()?,
    ))
}

pub(crate) struct Header {
    pub kind: [u8; 4],
    pub header: u64,
    pub size: u64,
}

pub(crate) fn header(data: &[u8], remaining: u64) -> Option<Header> {
    let short = be32(data, 0)?;
    let kind = data.get(4..8)?.try_into().ok()?;
    let (header, size) = match short {
        0 => (8, remaining),
        1 => (16, be64(data, 8)?),
        _ => (8, u64::from(short)),
    };
    (size >= header && size <= remaining).then_some(Header { kind, header, size })
}

pub(crate) fn children(data: &[u8]) -> impl Iterator<Item = ([u8; 4], &[u8])> {
    let mut rest = data;
    std::iter::from_fn(move || {
        let found = header(rest, rest.len() as u64)?;
        let size = usize::try_from(found.size).ok()?;
        let body = rest.get(usize::try_from(found.header).ok()?..size)?;
        rest = rest.get(size..)?;
        Some((found.kind, body))
    })
}

pub(crate) fn child<'a>(data: &'a [u8], path: &[&[u8; 4]]) -> Option<&'a [u8]> {
    path.iter().try_fold(data, |data, wanted| {
        children(data)
            .find(|(kind, _)| kind == *wanted)
            .map(|found| found.1)
    })
}
