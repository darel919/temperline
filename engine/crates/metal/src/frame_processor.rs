// SPDX-License-Identifier: AGPL-3.0-only

use std::ffi::c_float;
use std::sync::{Mutex, PoisonError};

use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyObject, NSObject};
use objc2::{AllocAnyThread, Encode, Encoding, extern_class, extern_methods};
use objc2_core_video::CVPixelBuffer;
use objc2_foundation::{NSArray, NSError, NSNumber};

use crate::surface::pixel_buffer;

const VALID_TIME: u32 = 1;

static STARTING: Mutex<()> = Mutex::new(());

#[link(name = "VideoToolbox", kind = "framework")]
unsafe extern "C" {}

#[repr(C)]
#[derive(Clone, Copy)]
struct Time {
    value: i64,
    timescale: i32,
    flags: u32,
    epoch: i64,
}

// SAFETY: the fields and their order are those of `CMTime`.
unsafe impl Encode for Time {
    const ENCODING: Encoding = Encoding::Struct(
        "?",
        &[i64::ENCODING, i32::ENCODING, u32::ENCODING, i64::ENCODING],
    );
}

extern_class!(
    #[unsafe(super(NSObject))]
    #[name = "VTLowLatencySuperResolutionScalerConfiguration"]
    struct ScalerConfiguration;
);

extern_class!(
    #[unsafe(super(NSObject))]
    #[name = "VTLowLatencySuperResolutionScalerParameters"]
    struct ScalerParameters;
);

extern_class!(
    #[unsafe(super(NSObject))]
    #[name = "VTFrameProcessorFrame"]
    struct Frame;
);

extern_class!(
    #[unsafe(super(NSObject))]
    #[name = "VTFrameProcessor"]
    struct Processor;
);

impl ScalerConfiguration {
    extern_methods!(
        #[unsafe(method(isSupported))]
        fn is_supported() -> bool;

        #[unsafe(method(supportedScaleFactorsForFrameWidth:frameHeight:))]
        fn factors(width: isize, height: isize) -> Retained<NSArray<NSNumber>>;

        #[unsafe(method(initWithFrameWidth:frameHeight:scaleFactor:))]
        fn init(
            this: Allocated<Self>,
            width: isize,
            height: isize,
            factor: c_float,
        ) -> Option<Retained<Self>>;
    );
}

impl ScalerParameters {
    extern_methods!(
        #[unsafe(method(initWithSourceFrame:destinationFrame:))]
        fn init(this: Allocated<Self>, source: &Frame, target: &Frame) -> Option<Retained<Self>>;
    );
}

impl Frame {
    extern_methods!(
        #[unsafe(method(initWithBuffer:presentationTimeStamp:))]
        fn init(
            this: Allocated<Self>,
            buffer: &CVPixelBuffer,
            time: Time,
        ) -> Option<Retained<Self>>;
    );

    fn of(buffer: &CVPixelBuffer) -> Option<Retained<Self>> {
        let start = Time {
            value: 0,
            timescale: 1,
            flags: VALID_TIME,
            epoch: 0,
        };
        Self::init(Self::alloc(), buffer, start)
    }
}

impl Processor {
    extern_methods!(
        #[unsafe(method(new))]
        fn new() -> Retained<Self>;

        #[unsafe(method(startSessionWithConfiguration:error:_))]
        fn start(&self, configuration: &AnyObject) -> Result<(), Retained<NSError>>;

        #[unsafe(method(processWithParameters:error:_))]
        fn process(&self, parameters: &AnyObject) -> Result<(), Retained<NSError>>;

        #[unsafe(method(endSession))]
        fn end(&self);
    );
}

#[derive(Clone)]
pub(crate) struct ScalerJob(Retained<ScalerParameters>);

// SAFETY: a job is immutable after it is made, and Objective-C reference counts are atomic.
unsafe impl Send for ScalerJob {}

impl ScalerJob {
    pub fn new(source: &CVPixelBuffer, target: &CVPixelBuffer) -> Option<Self> {
        let (source, target) = (Frame::of(source)?, Frame::of(target)?);
        ScalerParameters::init(ScalerParameters::alloc(), &source, &target).map(Self)
    }
}

pub(crate) struct ScalerSession(Retained<Processor>);

// SAFETY: the session is moved to one worker thread and only used there.
unsafe impl Send for ScalerSession {}

impl ScalerSession {
    pub fn start(width: usize, height: usize, factor: usize) -> Option<Self> {
        let (width, height, factor) = (width as isize, height as isize, factor as f32);
        let supported = ScalerConfiguration::is_supported()
            && ScalerConfiguration::factors(width, height)
                .iter()
                .any(|offered| offered.as_f32() == factor);
        if !supported {
            return None;
        }
        let configuration =
            ScalerConfiguration::init(ScalerConfiguration::alloc(), width, height, factor)?;
        let _starting = STARTING.lock().unwrap_or_else(PoisonError::into_inner);
        drop(Self::open(&configuration)?);
        let session = Self::open(&configuration)?;
        let size = (width as usize, height as usize);
        session.processes(size, factor as usize).then_some(session)
    }

    fn processes(&self, (width, height): (usize, usize), factor: usize) -> bool {
        let source = pixel_buffer(width, height);
        let target = pixel_buffer(width * factor, height * factor);
        let (Ok(source), Ok(target)) = (source, target) else {
            return false;
        };
        ScalerJob::new(&source, &target).is_some_and(|job| self.run(&job))
    }

    fn open(configuration: &ScalerConfiguration) -> Option<Self> {
        let processor = Processor::new();
        processor.start(configuration).ok()?;
        Some(Self(processor))
    }

    pub fn run(&self, job: &ScalerJob) -> bool {
        self.0.process(&job.0).is_ok()
    }
}

impl Drop for ScalerSession {
    fn drop(&mut self) {
        self.0.end();
    }
}
