// SPDX-License-Identifier: AGPL-3.0-only

pub mod audio;
pub mod probe;
pub mod verify;
pub mod writer;

pub use audio::AudioReader;
pub use probe::probe;
pub use verify::{Expectation, VerifyError, verify};
pub use writer::{AudioTrack, MovieWriter, Sink, VideoTrack, WriteError};
