// SPDX-License-Identifier: AGPL-3.0-only

use std::future::poll_fn;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Poll, Waker};

use crate::CoreError;

type Watcher = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct State {
    watcher: Option<Watcher>,
    paused: bool,
    cancelled: bool,
    waiting: Vec<Waker>,
}

#[derive(Clone, Default)]
pub struct Control {
    state: Arc<Mutex<State>>,
}

impl Control {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn watch(&self, watcher: impl Fn() + Send + Sync + 'static) {
        self.state().watcher = Some(Arc::new(watcher));
    }

    pub fn unwatch(&self) {
        self.state().watcher = None;
    }

    pub fn pause(&self) {
        self.state().paused = true;
    }

    pub fn resume(&self) {
        self.release(|state| state.paused = false);
    }

    pub fn cancel(&self) {
        self.release(|state| state.cancelled = true);
    }

    pub fn is_paused(&self) -> bool {
        self.state().paused
    }

    pub fn is_cancelled(&self) -> bool {
        self.state().cancelled
    }

    pub async fn checkpoint(&self) -> Result<(), CoreError> {
        let watcher = self.state().watcher.clone();
        if let Some(watcher) = watcher {
            watcher();
        }
        poll_fn(|context| {
            let mut state = self.state();
            if state.cancelled {
                Poll::Ready(Err(CoreError::Cancelled))
            } else if state.paused {
                state.waiting.push(context.waker().clone());
                Poll::Pending
            } else {
                Poll::Ready(Ok(()))
            }
        })
        .await
    }

    fn release(&self, change: impl FnOnce(&mut State)) {
        let waiting = {
            let mut state = self.state();
            change(&mut state);
            std::mem::take(&mut state.waiting)
        };
        waiting.into_iter().for_each(Waker::wake);
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
