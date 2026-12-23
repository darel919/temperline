// SPDX-License-Identifier: AGPL-3.0-only

use temperline_gpu::EngineError;
use temperline_model::{EncodeError, MediaError};
use temperline_mp4::{VerifyError, WriteError};

#[derive(Debug)]
pub enum CoreError {
    Media(MediaError),
    Engine(EngineError),
    Encode(EncodeError),
    Write(WriteError),
    Verify(VerifyError),
    MismatchedParts,
    UnsupportedFilmCadence,
    NoFrames,
    Cancelled,
    Pipeline,
    Checkpoint(String),
    CheckpointMismatch,
}

impl std::fmt::Display for CoreError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Media(error) => error.fmt(formatter),
            Self::Engine(error) => error.fmt(formatter),
            Self::Encode(error) => error.fmt(formatter),
            Self::Write(error) => error.fmt(formatter),
            Self::Verify(error) => error.fmt(formatter),
            Self::MismatchedParts => formatter.write_str("the parts of the recording do not match"),
            Self::UnsupportedFilmCadence => formatter.write_str("film cadence is not supported"),
            Self::NoFrames => formatter.write_str("there are no frames to convert"),
            Self::Cancelled => formatter.write_str("cancelled"),
            Self::Pipeline => formatter.write_str("a conversion stage stopped unexpectedly"),
            Self::Checkpoint(message) => {
                write!(formatter, "the saved progress failed: {message}")
            }
            Self::CheckpointMismatch => formatter
                .write_str("the saved progress does not match this browser's video encoder"),
        }
    }
}

impl std::error::Error for CoreError {}

macro_rules! from_stage {
    ($($source:ty => $variant:ident),*) => {
        $(impl From<$source> for CoreError {
            fn from(error: $source) -> Self {
                Self::$variant(error)
            }
        })*
    };
}

from_stage!(MediaError => Media, EngineError => Engine, EncodeError => Encode, WriteError => Write, VerifyError => Verify);
