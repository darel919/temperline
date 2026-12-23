// SPDX-License-Identifier: AGPL-3.0-only

use temperline_core::TryByteSource;
use temperline_model::ByteSource;
use temperline_mp4::Sink;
use wasm_bindgen::JsValue;

use crate::bridge::{JsSink, JsSource};
use crate::message;

pub(crate) struct FileSource(pub JsSource);

// SAFETY: the module is built without atomics, so a value never leaves the one thread that made it.
unsafe impl Send for FileSource {}
// SAFETY: as above, there is no second thread to share it with.
unsafe impl Sync for FileSource {}

impl TryByteSource for FileSource {
    fn size(&self) -> u64 {
        self.0.byte_length() as u64
    }

    fn try_read_at(&self, offset: u64, buffer: &mut [u8]) -> Result<usize, String> {
        self.0
            .read(offset as f64, buffer)
            .map(|count| count as usize)
            .map_err(|error| format!("the file could not be read: {}", message(error)))
    }
}

pub(crate) struct FileSink(pub JsSink);

// SAFETY: the module is built without atomics, so a value never leaves the one thread that made it.
unsafe impl Send for FileSink {}
// SAFETY: as above, there is no second thread to share it with.
unsafe impl Sync for FileSink {}

fn storage(error: JsValue) -> std::io::Error {
    std::io::Error::other(message(error))
}

impl Sink for FileSink {
    fn write_at(&mut self, offset: u64, bytes: &[u8]) -> std::io::Result<()> {
        let written = self.0.write(offset as f64, bytes).map_err(storage)?;
        if written as usize == bytes.len() {
            Ok(())
        } else {
            Err(std::io::ErrorKind::StorageFull.into())
        }
    }
}

impl ByteSource for FileSink {
    fn len(&self) -> u64 {
        self.0.sink_length() as u64
    }

    fn read_at(&self, offset: u64, buffer: &mut [u8]) -> usize {
        self.0
            .read_back(offset as f64, buffer)
            .map_or(0, |count| count as usize)
    }
}
