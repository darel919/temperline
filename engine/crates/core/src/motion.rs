// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::Arc;

use temperline_analysis::stabilisation::{MotionAnalysis, MotionPathBuilder};
use temperline_model::{ClipInfo, DisplayShape, FrameSource, ScanType};

use crate::sequence::VideoSequence;
use crate::{Control, CoreError, Recording};

pub async fn analyse_motion(
    recording: &Recording,
    info: &ClipInfo,
    control: &Control,
) -> Result<MotionAnalysis, CoreError> {
    let mut builder = MotionPathBuilder::new(info.raster, info.shape, info.frame_rate, info.scan);
    let mut video = VideoSequence::whole(recording)?;
    while let Some(frame) = video.next_frame()? {
        control.checkpoint().await?;
        builder.push(&frame);
    }
    Ok(builder.finish())
}

#[derive(Default)]
pub struct MotionCache {
    held: Option<((ScanType, DisplayShape), Arc<MotionAnalysis>)>,
}

impl MotionCache {
    pub fn get(&self, info: &ClipInfo) -> Option<Arc<MotionAnalysis>> {
        self.held
            .as_ref()
            .filter(|(key, _)| *key == (info.scan, info.shape))
            .map(|(_, analysis)| analysis.clone())
    }

    pub fn insert(&mut self, info: &ClipInfo, analysis: MotionAnalysis) -> Arc<MotionAnalysis> {
        let analysis = Arc::new(analysis);
        self.held = Some(((info.scan, info.shape), analysis.clone()));
        analysis
    }
}
