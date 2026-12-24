// SPDX-License-Identifier: AGPL-3.0-only

mod backend;
mod config;
mod cpu;
mod engine;
mod error;
mod motion;

pub use backend::{
    Channels, DetailObservation, FilterBackend, FusionInput, FusionParameters, FusionReference,
    PlaneKind, ResidualParameters, ScaleParameters, SteadyLumaParameters, SteadyReference,
    StoredPlanes, WarpParameters,
};
pub use config::{DetailLevel, EngineConfiguration};
pub use cpu::{CpuBackend, CpuImage, CpuPending};
pub use engine::VideoEngine;
pub use error::EngineError;
