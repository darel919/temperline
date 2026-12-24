// SPDX-License-Identifier: AGPL-3.0-only

use temperline_core::Control;

use crate::status::{Failure, TL_OK, guard};

pub struct TlControl(pub(crate) Control);

#[unsafe(no_mangle)]
pub extern "C" fn tl_control_create() -> *mut TlControl {
    Box::into_raw(Box::new(TlControl(Control::new())))
}

fn with_control(control: *const TlControl, work: impl FnOnce(&Control)) -> i32 {
    guard(|| {
        // SAFETY: callers pass a live control or null.
        let control = unsafe { control.as_ref() }.ok_or_else(Failure::invalid_argument)?;
        work(&control.0);
        Ok(TL_OK)
    })
}

#[unsafe(no_mangle)]
/// # Safety
/// `control` must be null or live.
pub unsafe extern "C" fn tl_control_pause(control: *const TlControl) -> i32 {
    with_control(control, Control::pause)
}

#[unsafe(no_mangle)]
/// # Safety
/// `control` must be null or live.
pub unsafe extern "C" fn tl_control_resume(control: *const TlControl) -> i32 {
    with_control(control, Control::resume)
}

#[unsafe(no_mangle)]
/// # Safety
/// `control` must be null or live.
pub unsafe extern "C" fn tl_control_cancel(control: *const TlControl) -> i32 {
    with_control(control, Control::cancel)
}

#[unsafe(no_mangle)]
/// # Safety
/// `control` must be null or come from `tl_control_create` and not be used again.
pub unsafe extern "C" fn tl_control_destroy(control: *mut TlControl) {
    guard(|| {
        if !control.is_null() {
            // SAFETY: ownership returns from the caller exactly once.
            drop(unsafe { Box::from_raw(control) });
        }
        Ok(TL_OK)
    });
}

pub(crate) unsafe fn control_or_new(control: *const TlControl) -> Control {
    // SAFETY: callers pass a live control or null.
    unsafe { control.as_ref() }.map_or_else(Control::new, |control| control.0.clone())
}
