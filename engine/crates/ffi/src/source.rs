// SPDX-License-Identifier: AGPL-3.0-only

use std::ffi::c_void;

use temperline_model::ByteSource;

pub type TlReadAt = Option<unsafe extern "C" fn(*mut c_void, u64, *mut u8, usize) -> usize>;
pub type TlRelease = Option<unsafe extern "C" fn(*mut c_void)>;

pub(crate) struct CallbackSource {
    pub(crate) context: *mut c_void,
    pub(crate) length: u64,
    pub(crate) read: unsafe extern "C" fn(*mut c_void, u64, *mut u8, usize) -> usize,
    pub(crate) release: TlRelease,
}

// SAFETY: `tl_video_open` requires callbacks and a context that are usable from any thread.
unsafe impl Send for CallbackSource {}
// SAFETY: as above, including concurrent calls.
unsafe impl Sync for CallbackSource {}

impl ByteSource for CallbackSource {
    fn len(&self) -> u64 {
        self.length
    }

    fn read_at(&self, offset: u64, buffer: &mut [u8]) -> usize {
        // SAFETY: the callback writes at most `buffer.len()` bytes into `buffer`.
        let count = unsafe { (self.read)(self.context, offset, buffer.as_mut_ptr(), buffer.len()) };
        count.min(buffer.len())
    }
}

impl Drop for CallbackSource {
    fn drop(&mut self) {
        if let Some(release) = self.release {
            // SAFETY: the source is the context's only owner and releases it once.
            unsafe { release(self.context) };
        }
    }
}
