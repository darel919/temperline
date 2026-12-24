// SPDX-License-Identifier: AGPL-3.0-only

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, Waker};

use temperline_gpu::EngineError;

#[derive(Default)]
struct State {
    result: Option<Result<(), EngineError>>,
    waker: Option<Waker>,
}

#[derive(Clone, Default)]
pub(crate) struct Signal(Arc<Mutex<State>>);

impl Signal {
    pub fn finish(&self, result: Result<(), EngineError>) {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        state.result = Some(result);
        if let Some(waker) = state.waker.take() {
            waker.wake();
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn is_finished(&self) -> bool {
        let state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        state.result.is_some()
    }
}

impl Future for Signal {
    type Output = Result<(), EngineError>;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match state.result {
            Some(result) => Poll::Ready(result),
            None => {
                state.waker = Some(context.waker().clone());
                Poll::Pending
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) async fn next_task() -> Result<(), EngineError> {
    use wasm_bindgen::{JsCast, JsValue};

    let promise = js_sys::Promise::new(&mut |resolve, reject| {
        let global = js_sys::global();
        let scheduled = js_sys::Reflect::get(&global, &JsValue::from_str("setTimeout"))
            .and_then(|timer| timer.dyn_into::<js_sys::Function>())
            .and_then(|timer| timer.call1(&global, &resolve));
        if let Err(error) = scheduled {
            let _ = reject.call1(&JsValue::UNDEFINED, &error);
        }
    });
    wasm_bindgen_futures::JsFuture::from(promise)
        .await
        .map(|_| ())
        .map_err(|_| EngineError::RenderFailed)
}
