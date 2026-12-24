// SPDX-License-Identifier: AGPL-3.0-only

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineError {
    UnsupportedConfiguration,
    InvalidFrame,
    AllocationFailed,
    RenderFailed,
}

impl std::fmt::Display for EngineError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::UnsupportedConfiguration => "the picture size is not supported",
            Self::InvalidFrame => "the frame does not match the configured size",
            Self::AllocationFailed => "not enough memory for the picture buffers",
            Self::RenderFailed => "rendering failed",
        })
    }
}

impl std::error::Error for EngineError {}
