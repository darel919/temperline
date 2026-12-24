// SPDX-License-Identifier: AGPL-3.0-only

#[cfg(test)]
mod cancel;
#[cfg(test)]
mod codec;
#[cfg(test)]
mod control;
#[cfg(test)]
mod convert;
#[cfg(test)]
mod corrupt;
#[cfg(test)]
#[cfg(target_os = "macos")]
mod disk;
#[cfg(test)]
mod player;
#[cfg(test)]
mod resume;
#[cfg(test)]
mod support;
#[cfg(test)]
#[cfg(target_os = "macos")]
mod videotoolbox;
#[cfg(test)]
mod watched;
