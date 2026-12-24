// SPDX-License-Identifier: AGPL-3.0-only

use std::cell::RefCell;
use std::ffi::{CString, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};

use temperline_core::CoreError;
use temperline_gpu::EngineError;
use temperline_model::MediaError;
use temperline_mp4::WriteError;

pub const TL_OK: i32 = 0;
pub const TL_END: i32 = 1;
pub const TL_NOT_STANDARD_DEFINITION: i32 = 2;
pub const TL_UNREADABLE: i32 = 3;
pub const TL_COPY_PROTECTED: i32 = 4;
pub const TL_UNSUPPORTED_CONFIGURATION: i32 = 5;
pub const TL_INVALID_FRAME: i32 = 6;
pub const TL_ALLOCATION_FAILED: i32 = 7;
pub const TL_RENDER_FAILED: i32 = 8;
pub const TL_INVALID_ARGUMENT: i32 = 9;
pub const TL_PANIC: i32 = 10;
pub const TL_MISMATCHED_PARTS: i32 = 11;
pub const TL_UNSUPPORTED_FILM_CADENCE: i32 = 12;
pub const TL_NO_FRAMES: i32 = 13;
pub const TL_CANCELLED: i32 = 14;
pub const TL_VERIFICATION_FAILED: i32 = 15;
pub const TL_WRITE_FAILED: i32 = 16;
pub const TL_DISK_FULL: i32 = 17;
pub const TL_READ_FAILED: i32 = 18;
pub const TL_ENCODE_FAILED: i32 = 19;
pub const TL_OUTPUT_EXISTS: i32 = 20;

thread_local! {
    static MESSAGE: RefCell<CString> = RefCell::default();
}

pub(crate) struct Failure {
    code: i32,
    message: String,
}

impl Failure {
    pub(crate) fn new(code: i32, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub(crate) fn invalid_argument() -> Self {
        Self::new(TL_INVALID_ARGUMENT, "invalid argument")
    }

    pub(crate) fn writing(error: &std::io::Error) -> Self {
        use std::io::ErrorKind;
        let code = match error.kind() {
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => TL_DISK_FULL,
            ErrorKind::AlreadyExists => TL_OUTPUT_EXISTS,
            _ => TL_WRITE_FAILED,
        };
        Self::new(code, format!("could not write the movie: {error}"))
    }
}

impl From<CoreError> for Failure {
    fn from(error: CoreError) -> Self {
        let code = match error {
            CoreError::Media(error) => return error.into(),
            CoreError::Engine(error) => return error.into(),
            CoreError::Write(WriteError::Io(error)) => return Self::writing(&error),
            CoreError::Write(WriteError::Invalid(_)) => TL_WRITE_FAILED,
            CoreError::Encode(_) => TL_ENCODE_FAILED,
            CoreError::Verify(_) => TL_VERIFICATION_FAILED,
            CoreError::MismatchedParts => TL_MISMATCHED_PARTS,
            CoreError::UnsupportedFilmCadence => TL_UNSUPPORTED_FILM_CADENCE,
            CoreError::NoFrames => TL_NO_FRAMES,
            CoreError::Cancelled => TL_CANCELLED,
            CoreError::Pipeline | CoreError::Checkpoint(_) | CoreError::CheckpointMismatch => {
                TL_RENDER_FAILED
            }
        };
        Self::new(code, error.to_string())
    }
}

impl From<MediaError> for Failure {
    fn from(error: MediaError) -> Self {
        let code = match error {
            MediaError::NotStandardDefinition => TL_NOT_STANDARD_DEFINITION,
            MediaError::Unreadable => TL_UNREADABLE,
            MediaError::CopyProtected => TL_COPY_PROTECTED,
        };
        Self {
            code,
            message: error.to_string(),
        }
    }
}

impl From<EngineError> for Failure {
    fn from(error: EngineError) -> Self {
        let code = match error {
            EngineError::UnsupportedConfiguration => TL_UNSUPPORTED_CONFIGURATION,
            EngineError::InvalidFrame => TL_INVALID_FRAME,
            EngineError::AllocationFailed => TL_ALLOCATION_FAILED,
            EngineError::RenderFailed => TL_RENDER_FAILED,
        };
        Self {
            code,
            message: error.to_string(),
        }
    }
}

pub(crate) fn guard(work: impl FnOnce() -> Result<i32, Failure>) -> i32 {
    let failure = match catch_unwind(AssertUnwindSafe(work)) {
        Ok(Ok(code)) => return code,
        Ok(Err(failure)) => failure,
        Err(_) => Failure {
            code: TL_PANIC,
            message: "the engine stopped unexpectedly".into(),
        },
    };
    let message = CString::new(failure.message).unwrap_or_default();
    MESSAGE.with(|slot| *slot.borrow_mut() = message);
    failure.code
}

#[unsafe(no_mangle)]
pub extern "C" fn tl_last_error_message() -> *const c_char {
    catch_unwind(|| MESSAGE.with(|slot| slot.borrow().as_ptr())).unwrap_or(c"".as_ptr())
}
