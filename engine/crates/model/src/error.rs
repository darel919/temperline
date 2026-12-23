// SPDX-License-Identifier: AGPL-3.0-only

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaError {
    NotStandardDefinition,
    Unreadable,
    CopyProtected,
}

impl std::fmt::Display for MediaError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::NotStandardDefinition => "not standard definition video",
            Self::Unreadable => "the file could not be read",
            Self::CopyProtected => "the file is copy protected",
        })
    }
}

impl std::error::Error for MediaError {}
