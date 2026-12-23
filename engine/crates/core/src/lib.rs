// SPDX-License-Identifier: AGPL-3.0-only

mod analyse;
mod checkpoint;
mod control;
mod convert;
mod error;
mod motion;
mod preview;
mod recording;
mod sequence;
mod settings;
#[cfg(not(target_arch = "wasm32"))]
mod wait;
mod watched;

pub use analyse::{ClipAnalysis, SceneHintSource, analyse, inspect, no_hints};
pub use checkpoint::{Checkpoints, NoCheckpoints};
pub use control::Control;
pub use convert::{
    Conversion, ConversionResult, Progress, StageSafe, StageSeconds, convert, convert_checkpointed,
};
pub use error::CoreError;
pub use motion::{MotionCache, analyse_motion};
pub use preview::{Preview, PreviewRequest, render_preview};
pub use recording::Recording;
pub use settings::{ClipSettings, FieldOrderSetting, OutputSettings, ShapeSetting};
#[cfg(not(target_arch = "wasm32"))]
pub use wait::block_on;
pub use watched::{TryByteSource, Watched};
