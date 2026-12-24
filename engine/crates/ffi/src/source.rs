// SPDX-License-Identifier: AGPL-3.0-only

use std::ffi::c_void;
use std::sync::Arc;

use temperline_core::{TryByteSource, Watched};

pub const TL_READ_ERROR: usize = usize::MAX;

pub type TlReadAt = Option<unsafe extern "C" fn(*mut c_void, u64, *mut u8, usize) -> usize>;
pub type TlRelease = Option<unsafe extern "C" fn(*mut c_void)>;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TlSource {
    pub context: *mut c_void,
    pub length: u64,
    pub read: TlReadAt,
    pub release: TlRelease,
}

pub(crate) struct CallbackSource(TlSource);

// SAFETY: every call that accepts a `TlSource` requires a context and callbacks usable from any thread.
unsafe impl Send for CallbackSource {}
// SAFETY: as above, including concurrent calls.
unsafe impl Sync for CallbackSource {}

pub(crate) type Source = Arc<Watched<CallbackSource>>;

pub(crate) fn adopt(source: TlSource) -> Source {
    Arc::new(Watched::new(CallbackSource(source)))
}

impl TryByteSource for CallbackSource {
    fn size(&self) -> u64 {
        self.0.length
    }

    fn try_read_at(&self, offset: u64, buffer: &mut [u8]) -> Result<usize, String> {
        let count = self.0.read.map_or(TL_READ_ERROR, |read| {
            // SAFETY: the callback writes at most `buffer.len()` bytes into `buffer`.
            unsafe { read(self.0.context, offset, buffer.as_mut_ptr(), buffer.len()) }
        });
        let ended_early = count == 0 && !buffer.is_empty() && offset < self.0.length;
        if count == TL_READ_ERROR || ended_early {
            return Err(format!("the file could not be read at byte {offset}"));
        }
        Ok(count.min(buffer.len()))
    }
}

impl Drop for CallbackSource {
    fn drop(&mut self) {
        if let Some(release) = self.0.release {
            // SAFETY: the source is the context's only owner and releases it once.
            unsafe { release(self.0.context) };
        }
    }
}
