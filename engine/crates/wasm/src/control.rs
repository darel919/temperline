// SPDX-License-Identifier: AGPL-3.0-only

use js_sys::Function;
use temperline_core::Control;
use wasm_bindgen::prelude::*;

struct Poll(Function);

// SAFETY: the module is built without atomics, so a value never leaves the one thread that made it.
unsafe impl Send for Poll {}
// SAFETY: as above, there is no second thread to share it with.
unsafe impl Sync for Poll {}

impl Poll {
    fn call(&self) -> Result<JsValue, JsValue> {
        self.0.call0(&JsValue::NULL)
    }
}

#[wasm_bindgen]
#[derive(Clone, Default)]
pub struct JobControl {
    control: Control,
}

#[wasm_bindgen]
impl JobControl {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn share(&self) -> JobControl {
        self.clone()
    }

    pub fn watch(&self, poll: Function) {
        let poll = Poll(poll);
        let control = self.control.clone();
        self.control.watch(move || {
            if poll.call().is_err() {
                control.cancel();
            }
        });
    }

    pub fn unwatch(&self) {
        self.control.unwatch();
    }

    pub fn pause(&self) {
        self.control.pause();
    }

    pub fn resume(&self) {
        self.control.resume();
    }

    pub fn cancel(&self) {
        self.control.cancel();
    }

    #[wasm_bindgen(js_name = isCancelled)]
    pub fn is_cancelled(&self) -> bool {
        self.control.is_cancelled()
    }
}

impl JobControl {
    pub(crate) fn core(&self) -> &Control {
        &self.control
    }
}
