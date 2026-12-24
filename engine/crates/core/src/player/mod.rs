// SPDX-License-Identifier: AGPL-3.0-only

mod engines;
mod playback;
mod still;

use std::sync::{Arc, Mutex, PoisonError};

use temperline_analysis::stabilisation::StabilisationPlan;
use temperline_colour::{ColourPlan, ColourTableCache, ManualAdjustment};
use temperline_gpu::{EngineError, FilterBackend};
use temperline_model::{ClipInfo, OutputFrame, Rational};

use crate::{ClipAnalysis, ClipSettings, CoreError, OutputSettings, Recording, StoredMotion};

use engines::{Engines, Shared, Wanted};
use playback::Playback;

#[derive(Clone, Copy)]
pub struct PlayerSettings<'a> {
    pub analysis: &'a ClipAnalysis,
    pub clip: &'a ClipSettings,
    pub output: OutputSettings,
    pub full_quality: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Configured {
    pub rebuilt: bool,
    pub needs_motion: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Still {
    pub before: Option<OutputFrame>,
    pub after: Option<OutputFrame>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Step {
    pub before: Option<OutputFrame>,
    pub after: Vec<OutputFrame>,
    pub ended: bool,
}

struct Prepared {
    info: ClipInfo,
    strength: f64,
}

pub struct Player<B: FilterBackend, F> {
    recording: Recording,
    backend: F,
    shared: Shared,
    engines: Option<Engines<B>>,
    prepared: Option<Prepared>,
    motion: Option<Arc<StoredMotion>>,
    playback: Option<Playback>,
}

impl<B, F> Player<B, F>
where
    B: FilterBackend,
    F: FnMut() -> Result<B, EngineError>,
{
    pub fn new(recording: Recording, backend: F) -> Self {
        let colour = ColourTableCache::new(ColourPlan::default(), ManualAdjustment::neutral());
        Self {
            recording,
            backend,
            shared: Shared {
                colour: Arc::new(Mutex::new(colour)),
                stabilisation: Arc::new(Mutex::new(StabilisationPlan::off())),
            },
            engines: None,
            prepared: None,
            motion: None,
            playback: None,
        }
    }

    pub fn configure(&mut self, settings: PlayerSettings<'_>) -> Result<Configured, CoreError> {
        let info = settings.clip.applied(&settings.analysis.info);
        let wanted = Wanted::new(&info, &settings);
        {
            let mut colour = self
                .shared
                .colour
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            colour.set_plan(settings.analysis.colour.clone());
            colour.set_manual(settings.clip.manual_adjustment());
        }
        let rebuilt = self
            .engines
            .as_ref()
            .is_none_or(|engines| engines.failed || engines.wanted != wanted);
        if rebuilt {
            self.rebuild(wanted)?;
        }
        let strength = settings.clip.stabilisation.unwrap_or(0.0);
        self.prepared = Some(Prepared { info, strength });
        let needs_motion = !self.stabilise();
        Ok(Configured {
            rebuilt,
            needs_motion,
        })
    }

    fn rebuild(&mut self, wanted: Wanted) -> Result<(), CoreError> {
        self.playback = None;
        self.engines = None;
        self.engines = Some(Engines::new(wanted, &mut self.backend, &self.shared)?);
        Ok(())
    }

    pub fn set_motion(&mut self, motion: Arc<StoredMotion>) -> bool {
        self.motion = Some(motion);
        self.stabilise()
    }

    pub async fn still(&mut self, time: Rational) -> Result<Still, CoreError> {
        let period = self.frame_period()?;
        self.playback = None;
        if let Some(engines) = self.engines.as_ref().filter(|engines| engines.failed) {
            self.rebuild(engines.wanted)?;
        }
        let engines = self.engines.as_mut().ok_or(CoreError::NoFrames)?;
        let outcome = still::render(&self.recording, engines, time, period).await;
        engines.noting(outcome)
    }

    pub async fn refresh(&mut self, time: Rational) -> Result<Still, CoreError> {
        let engines = self.engines.as_mut().ok_or(CoreError::NoFrames)?;
        let outcome = engines.paused().render_last_again().await;
        match engines.noting(outcome.map_err(CoreError::from))? {
            Some(after) => Ok(Still {
                before: None,
                after: Some(after),
            }),
            None => self.still(time).await,
        }
    }

    pub fn start(&mut self, time: Rational) -> Result<(), CoreError> {
        self.stop();
        self.playback = Some(Playback::new(&self.recording, time)?);
        Ok(())
    }

    pub async fn step(&mut self) -> Result<Step, CoreError> {
        let period = self.frame_period()?;
        let engines = self.engines.as_mut().ok_or(CoreError::NoFrames)?;
        let playback = self.playback.as_mut().ok_or(CoreError::NoFrames)?;
        let outcome = playback.step(engines, period).await;
        engines.noting(outcome)
    }

    pub fn next_audio(
        &mut self,
        until: Rational,
    ) -> Result<Option<temperline_model::AudioPacket>, CoreError> {
        match &mut self.playback {
            Some(playback) => playback.next_audio(until),
            None => Ok(None),
        }
    }

    pub fn stop(&mut self) {
        self.playback = None;
        if let Some(engines) = &mut self.engines {
            engines.playing.reset();
        }
    }

    fn frame_period(&self) -> Result<Rational, CoreError> {
        let rate = self
            .prepared
            .as_ref()
            .ok_or(CoreError::NoFrames)?
            .info
            .frame_rate;
        Ok(Rational::new(rate.denominator(), rate.numerator()))
    }

    fn stabilise(&mut self) -> bool {
        let Some(prepared) = &self.prepared else {
            return true;
        };
        let wanted = prepared.strength > 0.0;
        let found = self
            .motion
            .as_ref()
            .filter(|motion| wanted && motion.matches(&prepared.info));
        let plan = found.map_or_else(StabilisationPlan::off, |motion| {
            motion.analysis.plan(prepared.strength)
        });
        let ready = !wanted || found.is_some();
        *self
            .shared
            .stabilisation
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = plan;
        ready
    }
}
