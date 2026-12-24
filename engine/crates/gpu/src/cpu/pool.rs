// SPDX-License-Identifier: AGPL-3.0-only

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock, PoisonError};

type Task = dyn Fn(usize) + Sync;
type Panic = Box<dyn Any + Send>;

#[derive(Clone, Copy)]
struct Job {
    task: *const Task,
    next: *const AtomicUsize,
    count: usize,
}

// SAFETY: both pointers stay valid while the job is published or a worker is active, and the pointees are Sync.
unsafe impl Send for Job {}

#[derive(Default)]
struct State {
    job: Option<Job>,
    generation: u64,
    active: usize,
    failure: Option<Panic>,
}

#[derive(Default)]
struct Pool {
    state: Mutex<State>,
    published: Condvar,
    finished: Condvar,
}

impl Pool {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn serve(&self) {
        let mut seen = 0;
        let mut state = self.lock();
        loop {
            match state.job {
                Some(job) if state.generation != seen => {
                    seen = state.generation;
                    state.active += 1;
                    drop(state);
                    // SAFETY: `active` was raised under the lock, so the publisher waits for this worker.
                    let outcome = catch_unwind(AssertUnwindSafe(|| unsafe { drain(job) }));
                    state = self.lock();
                    state.active -= 1;
                    if let Err(failure) = outcome {
                        state.failure = Some(failure);
                    }
                    if state.active == 0 {
                        self.finished.notify_all();
                    }
                }
                _ => {
                    state = self
                        .published
                        .wait(state)
                        .unwrap_or_else(PoisonError::into_inner);
                }
            }
        }
    }
}

unsafe fn drain(job: Job) {
    // SAFETY: the caller guarantees the job's pointers are live.
    let (task, next) = unsafe { (&*job.task, &*job.next) };
    loop {
        let index = next.fetch_add(1, Ordering::Relaxed);
        if index >= job.count {
            return;
        }
        task(index);
    }
}

struct Published<'a>(&'a Pool);

impl Published<'_> {
    fn retire(&self) -> Option<Panic> {
        let mut state = self.0.lock();
        state.job = None;
        while state.active > 0 {
            state = self
                .0
                .finished
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
        state.failure.take()
    }
}

impl Drop for Published<'_> {
    fn drop(&mut self) {
        self.retire();
    }
}

pub(super) fn parallelism() -> usize {
    static AVAILABLE: OnceLock<usize> = OnceLock::new();
    if cfg!(target_arch = "wasm32") {
        return 1;
    }
    *AVAILABLE.get_or_init(|| std::thread::available_parallelism().map_or(1, usize::from))
}

fn pool() -> &'static Pool {
    static POOL: OnceLock<&'static Pool> = OnceLock::new();
    POOL.get_or_init(|| {
        let pool: &'static Pool = Box::leak(Box::default());
        for _ in 1..parallelism() {
            let spawned = std::thread::Builder::new()
                .name("temperline-cpu".into())
                .spawn(move || pool.serve());
            if spawned.is_err() {
                break;
            }
        }
        pool
    })
}

pub(super) fn run(count: usize, task: &(dyn Fn(usize) + Sync)) {
    let inline = || (0..count).for_each(task);
    if count <= 1 || parallelism() <= 1 {
        return inline();
    }
    let pool = pool();
    let next = AtomicUsize::new(0);
    // SAFETY: only the lifetime is erased, and `Published` blocks until every worker has left before the borrow ends.
    let task: *const Task =
        unsafe { std::mem::transmute::<*const (dyn Fn(usize) + Sync + '_), *const Task>(task) };
    let job = Job {
        task,
        next: &next,
        count,
    };
    {
        let mut state = pool.lock();
        if state.job.is_some() || state.active > 0 {
            drop(state);
            return inline();
        }
        state.job = Some(job);
        state.generation += 1;
    }
    let published = Published(pool);
    pool.published.notify_all();
    // SAFETY: `task` and `next` are borrowed by this frame.
    unsafe { drain(job) };
    if let Some(failure) = published.retire() {
        resume_unwind(failure);
    }
}

pub(super) struct Shared<T>(*mut T);

// SAFETY: `Shared` only hands out disjoint chunks, so sharing it moves `T: Send` values between threads.
unsafe impl<T: Send> Sync for Shared<T> {}

impl<T> Shared<T> {
    pub(super) fn new(data: &mut [T]) -> Self {
        Self(data.as_mut_ptr())
    }

    pub(super) unsafe fn chunk<'a>(&self, start: usize, length: usize) -> &'a mut [T] {
        // SAFETY: the caller keeps the range inside the slice and claims each range once.
        unsafe { std::slice::from_raw_parts_mut(self.0.add(start), length) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_index_runs_once_even_with_competing_callers() {
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    for _ in 0..200 {
                        let hits: Vec<_> = (0..37).map(|_| AtomicUsize::new(0)).collect();
                        run(hits.len(), &|index| {
                            hits[index].fetch_add(1, Ordering::Relaxed);
                        });
                        assert!(hits.iter().all(|hit| hit.load(Ordering::Relaxed) == 1));
                    }
                });
            }
        });
    }

    #[test]
    fn a_panic_reaches_the_caller_and_leaves_the_pool_usable() {
        let outcome = catch_unwind(|| run(64, &|index| assert!(index != 40)));
        assert!(outcome.is_err());
        let total = AtomicUsize::new(0);
        run(64, &|_| {
            total.fetch_add(1, Ordering::Relaxed);
        });
        assert_eq!(total.into_inner(), 64);
    }
}
