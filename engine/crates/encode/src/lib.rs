// SPDX-License-Identifier: AGPL-3.0-only

#[cfg(target_os = "macos")]
mod videotoolbox;

#[cfg(target_os = "macos")]
pub use videotoolbox::{H264_QUALITY, HEVC_QUALITY, VideoToolboxEncoder};
