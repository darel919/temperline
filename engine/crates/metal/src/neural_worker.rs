// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{Builder, JoinHandle};

use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::ProtocolObject;
use objc2_metal::{MTLDevice, MTLSharedEvent};

use crate::device::Device;

const PATIENCE_MILLISECONDS: u64 = 10_000;

#[derive(Clone)]
pub(crate) struct Timeline(pub Retained<ProtocolObject<dyn MTLSharedEvent>>);

// SAFETY: Metal shared events exist to be waited on and signalled from several threads.
unsafe impl Send for Timeline {}

struct Request<J> {
    job: J,
    ticket: u64,
}

pub(crate) struct NeuralWorker<J> {
    pub ready: Timeline,
    pub done: Timeline,
    requests: Option<Sender<Request<J>>>,
    failed: Arc<AtomicBool>,
    last: u64,
    thread: Option<JoinHandle<()>>,
}

fn serve<J>(
    run: impl Fn(&J) -> bool,
    [ready, done]: &[Timeline; 2],
    requests: &Receiver<Request<J>>,
    failed: &AtomicBool,
) {
    for Request { job, ticket } in requests {
        let finished = autoreleasepool(|_| {
            ready
                .0
                .waitUntilSignaledValue_timeoutMS(ticket, PATIENCE_MILLISECONDS)
                && run(&job)
        });
        if !finished {
            failed.store(true, Ordering::Release);
        }
        done.0.setSignaledValue(ticket);
    }
}

impl<J: Send + 'static> NeuralWorker<J> {
    pub fn start(device: &Device, run: impl Fn(&J) -> bool + Send + 'static) -> Option<Self> {
        let ready = Timeline(device.newSharedEvent()?);
        let done = Timeline(device.newSharedEvent()?);
        let failed = Arc::new(AtomicBool::new(false));
        let (requests, incoming) = channel();
        let (events, failures) = ([ready.clone(), done.clone()], Arc::clone(&failed));
        let thread = Builder::new()
            .name("temperline-neural".into())
            .spawn(move || serve(run, &events, &incoming, &failures))
            .ok()?;
        Some(Self {
            ready,
            done,
            requests: Some(requests),
            failed,
            last: 0,
            thread: Some(thread),
        })
    }

    pub fn next_ticket(&mut self) -> u64 {
        self.last += 1;
        self.last
    }

    pub fn send(&self, job: J, ticket: u64) {
        let sent = self
            .requests
            .as_ref()
            .is_some_and(|requests| requests.send(Request { job, ticket }).is_ok());
        if !sent {
            self.failed.store(true, Ordering::Release);
            self.done.0.setSignaledValue(ticket);
        }
    }

    pub fn failed(&self) -> bool {
        self.failed.load(Ordering::Acquire)
    }
}

impl<J> Drop for NeuralWorker<J> {
    fn drop(&mut self) {
        self.requests = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use objc2_metal::MTLCreateSystemDefaultDevice;

    use super::*;

    #[test]
    fn a_later_field_never_releases_an_earlier_one() {
        let device = MTLCreateSystemDefaultDevice().expect("a Metal device");
        let (release, held) = channel::<()>();
        let run = move |_: &()| held.recv_timeout(Duration::from_secs(2)).is_ok();
        let mut worker = NeuralWorker::start(&device, run).expect("a worker");
        let tickets = [worker.next_ticket(), worker.next_ticket()];
        for ticket in tickets {
            worker.ready.0.setSignaledValue(ticket);
            worker.send((), ticket);
        }
        let finished = |ticket| worker.done.0.waitUntilSignaledValue_timeoutMS(ticket, 50);
        assert!(!finished(tickets[0]));
        release.send(()).expect("the worker is waiting");
        assert!(finished(tickets[0]) && !finished(tickets[1]));
        release.send(()).expect("the worker is waiting");
        assert!(finished(tickets[1]) && !worker.failed());
    }
}
