// SPDX-License-Identifier: AGPL-3.0-only

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

const THREADS: usize = 4;

type Job = Box<dyn FnOnce() + Send>;

pub(crate) struct Ticket<T>(Receiver<T>);

impl<T> Ticket<T> {
    pub fn wait(self) -> Option<T> {
        self.0.recv().ok()
    }
}

pub(crate) fn submit<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Ticket<T> {
    let (sender, receiver) = mpsc::channel();
    let job: Job = Box::new(move || {
        let _abandoned = sender.send(work());
    });
    match queue() {
        Some(queue) => {
            if let Err(refused) = queue.send(job) {
                (refused.0)();
            }
        }
        None => job(),
    }
    Ticket(receiver)
}

fn queue() -> Option<&'static Sender<Job>> {
    static QUEUE: OnceLock<Option<Sender<Job>>> = OnceLock::new();
    QUEUE.get_or_init(start).as_ref()
}

fn start() -> Option<Sender<Job>> {
    if cfg!(target_arch = "wasm32") {
        return None;
    }
    let available = std::thread::available_parallelism().map_or(1, usize::from);
    let (sender, receiver) = mpsc::channel::<Job>();
    let receiver = Arc::new(Mutex::new(receiver));
    let started = (0..THREADS.min(available))
        .filter_map(|_| {
            let receiver = Arc::clone(&receiver);
            std::thread::Builder::new()
                .name("temperline-motion".into())
                .spawn(move || serve(&receiver))
                .ok()
        })
        .count();
    (started > 0).then_some(sender)
}

fn serve(receiver: &Mutex<Receiver<Job>>) {
    loop {
        let next = receiver
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .recv();
        let Ok(job) = next else {
            return;
        };
        let _reported_by_the_ticket = catch_unwind(AssertUnwindSafe(job));
    }
}
