// SPDX-License-Identifier: AGPL-3.0-only

#![cfg(target_arch = "wasm32")]

mod backend;
mod bridge;
mod checkpoints;
mod control;
mod conversion;
mod encoder;
mod facts;
mod io;
mod preview;
mod proxy;
mod session;
mod settings;

pub use backend::FilterPath;
pub use control::JobControl;
pub use conversion::{ConversionRequest, ConversionSummary};
pub use facts::Facts;
pub use preview::{Picture, PreviewPictures};
pub use proxy::{Proxy, ProxyFrame};
pub use session::Session;
pub use settings::{ClipOptions, OutputOptions};

pub(crate) fn failed(error: impl std::fmt::Display) -> wasm_bindgen::JsError {
    wasm_bindgen::JsError::new(&error.to_string())
}

pub(crate) fn message(error: wasm_bindgen::JsValue) -> String {
    String::from(js_sys::Error::from(error).message())
}
