// SPDX-License-Identifier: AGPL-3.0-only

use js_sys::{Array, Uint8Array};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    pub type JsSource;

    #[wasm_bindgen(method, js_name = byteLength)]
    pub fn byte_length(this: &JsSource) -> f64;

    #[wasm_bindgen(method, catch)]
    pub fn read(this: &JsSource, offset: f64, buffer: &mut [u8]) -> Result<u32, JsValue>;

    pub type JsSink;

    #[wasm_bindgen(method, catch)]
    pub fn write(this: &JsSink, offset: f64, bytes: &[u8]) -> Result<u32, JsValue>;

    #[wasm_bindgen(method, js_name = byteLength)]
    pub fn sink_length(this: &JsSink) -> f64;

    #[wasm_bindgen(method, js_name = read, catch)]
    pub fn read_back(this: &JsSink, offset: f64, buffer: &mut [u8]) -> Result<u32, JsValue>;

    pub type JsCheckpoints;

    #[wasm_bindgen(method, catch)]
    pub async fn load(this: &JsCheckpoints, number: u32) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, catch)]
    pub async fn save(
        this: &JsCheckpoints,
        number: u32,
        bytes: Uint8Array,
    ) -> Result<JsValue, JsValue>;

    pub type JsEncoder;

    #[wasm_bindgen(method, catch)]
    pub fn configure(
        this: &JsEncoder,
        width: u32,
        height: u32,
        ten_bit_input: bool,
        frame_rate: f64,
        pal: bool,
    ) -> Result<String, JsValue>;

    #[wasm_bindgen(method, catch)]
    pub fn encode(
        this: &JsEncoder,
        luma: Uint8Array,
        chroma: Uint8Array,
        timestamp: f64,
    ) -> Result<Array, JsValue>;

    #[wasm_bindgen(method, catch)]
    pub fn finish(this: &JsEncoder) -> Result<Array, JsValue>;

    #[wasm_bindgen(method)]
    pub fn description(this: &JsEncoder) -> Option<Vec<u8>>;

    pub type JsChunk;

    #[wasm_bindgen(method, getter)]
    pub fn data(this: &JsChunk) -> Uint8Array;

    #[wasm_bindgen(method, getter)]
    pub fn timestamp(this: &JsChunk) -> f64;

    #[wasm_bindgen(method, getter)]
    pub fn keyframe(this: &JsChunk) -> bool;
}
