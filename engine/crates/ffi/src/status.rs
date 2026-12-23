// SPDX-License-Identifier: AGPL-3.0-only

use std::cell::RefCell;
use std::ffi::{CString, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};

use temperline_gpu::EngineError;
use temperline_model::MediaError;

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

thread_local! {
    static MESSAGE: RefCell<CString> = RefCell::default();
}

pub(crate) struct Failure {
    code: i32,
    message: String,
}

impl Failure {
    pub(crate) fn invalid_argument() -> Self {
        Self {
            code: TL_INVALID_ARGUMENT,
            message: "invalid argument".into(),
        }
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
