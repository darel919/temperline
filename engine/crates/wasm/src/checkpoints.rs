// SPDX-License-Identifier: AGPL-3.0-only

use js_sys::Uint8Array;
use temperline_core::Checkpoints;
use wasm_bindgen::JsCast;

use crate::bridge::JsCheckpoints;
use crate::message;

const CHUNK_SECONDS: u32 = 10;

pub(crate) struct WebCheckpoints(pub Option<JsCheckpoints>);

impl Checkpoints for WebCheckpoints {
    fn chunk_seconds(&self) -> Option<u32> {
        self.0.as_ref().map(|_| CHUNK_SECONDS)
    }

    async fn load(&mut self, number: u32) -> Result<Option<Vec<u8>>, String> {
        let Some(store) = &self.0 else {
            return Ok(None);
        };
        let stored = store.load(number).await.map_err(message)?;
        Ok(stored
            .dyn_into::<Uint8Array>()
            .ok()
            .map(|bytes| bytes.to_vec()))
    }

    async fn save(&mut self, number: u32, bytes: Vec<u8>) -> Result<(), String> {
        let Some(store) = &self.0 else {
            return Ok(());
        };
        store
            .save(number, Uint8Array::from(bytes.as_slice()))
            .await
            .map(|_| ())
            .map_err(message)
    }
}
