// SPDX-License-Identifier: AGPL-3.0-only

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use temperline_analysis::stabilisation::MotionAnalysis;
use temperline_core::{
    ClipAnalysis, ClipSettings, Control, CoreError, MotionCache, Recording, Watched, analyse,
    analyse_motion, no_hints,
};
use wasm_bindgen::prelude::*;

use crate::bridge::JsSource;
use crate::facts::Facts;
use crate::failed;
use crate::io::FileSource;

#[wasm_bindgen]
pub struct Session {
    pub(crate) recording: Recording,
    source: Arc<Watched<FileSource>>,
    analysis: RefCell<Option<Rc<ClipAnalysis>>>,
    motion: RefCell<MotionCache>,
}

#[wasm_bindgen]
impl Session {
    #[wasm_bindgen(constructor)]
    pub fn open(source: JsSource) -> Result<Session, JsError> {
        let source = Arc::new(Watched::new(FileSource(source)));
        let recording = Recording::open(vec![source.clone()]);
        if let Some(failure) = source.take_failure() {
            return Err(failed(failure));
        }
        Ok(Self {
            recording: recording.map_err(failed)?,
            source,
            analysis: RefCell::new(None),
            motion: RefCell::default(),
        })
    }

    pub async fn facts(&self) -> Result<Facts, JsError> {
        let analysis = self.analysis(&Control::new()).await;
        self.check_source()?;
        let analysis = analysis.map_err(failed)?;
        Ok(Facts::new(&analysis))
    }
}

impl Session {
    pub(crate) fn check_source(&self) -> Result<(), JsError> {
        match self.source.take_failure() {
            Some(failure) => {
                *self.analysis.borrow_mut() = None;
                *self.motion.borrow_mut() = MotionCache::default();
                Err(failed(failure))
            }
            None => Ok(()),
        }
    }

    pub(crate) async fn analysis(&self, control: &Control) -> Result<Rc<ClipAnalysis>, CoreError> {
        let cached = self.analysis.borrow().clone();
        if let Some(found) = cached {
            return Ok(found);
        }
        let found = Rc::new(analyse(&self.recording, &mut no_hints, control).await?);
        *self.analysis.borrow_mut() = Some(found.clone());
        Ok(found)
    }

    pub(crate) async fn motion(
        &self,
        clip: &ClipSettings,
    ) -> Result<Arc<MotionAnalysis>, CoreError> {
        let analysis = self.analysis(&Control::new()).await?;
        let info = clip.applied(&analysis.info);
        let cached = self.motion.borrow().get(&info);
        if let Some(found) = cached {
            return Ok(found);
        }
        let found = analyse_motion(&self.recording, &info, &Control::new()).await?;
        Ok(self.motion.borrow_mut().insert(&info, found))
    }
}
