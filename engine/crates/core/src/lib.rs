// SPDX-License-Identifier: AGPL-3.0-only

mod analyse;
mod bytes;
mod checkpoint;
mod control;
mod convert;
mod error;
mod motion;
mod player;
mod preview;
mod proxy;
mod recording;
mod sequence;
mod settings;
mod stored_analysis;
mod stored_motion;
mod thumbnail;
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
pub use player::{Configured, Player, PlayerSettings, Step, Still};
pub use preview::{Preview, PreviewRequest, render_preview};
pub use proxy::{ProxyPicture, side_by_side};
pub use recording::Recording;
pub use settings::{ClipSettings, FieldOrderSetting, OutputSettings, ShapeSetting};
pub use stored_motion::StoredMotion;
pub use thumbnail::{Thumbnail, thumbnail};
#[cfg(not(target_arch = "wasm32"))]
pub use wait::block_on;
pub use watched::{TryByteSource, Watched};
