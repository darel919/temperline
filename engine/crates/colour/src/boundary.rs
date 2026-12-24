// SPDX-License-Identifier: AGPL-3.0-only

use crate::scene_cut::SceneCutDetector;
use temperline_model::VideoFrame;

const FRAME_LIMIT: usize = 120;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShotBoundary {
    pub start: f64,
    pub continuous: bool,
}

impl ShotBoundary {
    pub fn between_frames(earlier: f64, later: f64, frames: &[VideoFrame]) -> Self {
        let midpoint = Self {
            start: (earlier + later) / 2.0,
            continuous: true,
        };
        let ranges = SceneCutDetector::shots(frames, SceneCutDetector::DEFAULT_THRESHOLD);
        if ranges.len() <= 1 {
            return midpoint;
        }
        match ranges.last().and_then(|cut| frames.get(cut.start)) {
            Some(frame) => Self {
                start: frame.presentation_time.seconds(),
                continuous: false,
            },
            None => midpoint,
        }
    }
}

pub fn collect_window<E>(
    frames: impl IntoIterator<Item = Result<VideoFrame, E>>,
    earlier: f64,
    later: f64,
) -> Result<Vec<VideoFrame>, E> {
    let mut frames = frames.into_iter();
    let mut kept = Vec::new();
    while kept.len() < FRAME_LIMIT {
        let Some(frame) = frames.next().transpose()? else {
            break;
        };
        let time = frame.presentation_time.seconds();
        if time < earlier {
            continue;
        }
        kept.push(frame);
        if time >= later {
            break;
        }
    }
    Ok(kept)
}
