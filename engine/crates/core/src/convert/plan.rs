// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::{Arc, Mutex, PoisonError};

use temperline_analysis::stabilisation::StabilisationPlan;
use temperline_analysis::{TrimRange, TrimWindow, output_size};
use temperline_colour::{ColourPlan, ColourTableCache, ManualAdjustment};
use temperline_gpu::{EngineConfiguration, FilterBackend, VideoEngine};
use temperline_model::{ClipInfo, Rational, ScanType, VideoCodec};

use super::Conversion;
use crate::{Control, CoreError, analyse_motion};

const NOISE_LEVEL: f32 = 0.008;

pub(crate) type ColourCache = Arc<Mutex<ColourTableCache>>;

pub(crate) struct Plan {
    pub configuration: EngineConfiguration,
    pub frame_period: Rational,
    pub output_period: Rational,
    pub window: TrimWindow,
    pub start: Rational,
    pub audio_limit: Rational,
    pub expected_frames: u64,
    colour: ColourPlan,
    manual: ManualAdjustment,
    stabilisation: StabilisationPlan,
}

impl Plan {
    pub(crate) async fn prepare(
        request: &Conversion<'_>,
        control: &Control,
    ) -> Result<Self, CoreError> {
        let info = request.clip.applied(&request.analysis.info);
        if request.recording.info().uses_repeat_first_field {
            return Err(CoreError::UnsupportedFilmCadence);
        }
        let configuration = configuration(request, &info);
        let frame_period =
            Rational::new(info.frame_rate.denominator(), info.frame_rate.numerator());
        let fields = if info.scan == ScanType::Progressive {
            1
        } else {
            2
        };
        let output_period = frame_period * Rational::new(1, fields);
        let total = request.recording.info().duration;
        let trim = sampled(request.clip.trim, request.sample_seconds);
        let window = TrimWindow::new(trim.as_ref(), total, output_period);
        let (start, end, expected_frames) = grid(&window, total, output_period)?;
        let tail = Rational::new(1, 10);
        let audio_limit = if window.contains(total) {
            total + tail
        } else {
            end
        };
        let stabilisation = match request
            .clip
            .stabilisation
            .filter(|&strength| strength > 0.0)
        {
            Some(strength) => analyse_motion(request.recording, &info, control)
                .await?
                .plan(strength),
            None => StabilisationPlan::off(),
        };
        Ok(Self {
            configuration,
            frame_period,
            output_period,
            window,
            start,
            audio_limit,
            expected_frames,
            colour: request.analysis.colour.clone(),
            manual: request.clip.manual_adjustment(),
            stabilisation,
        })
    }

    pub(crate) fn equip<B: FilterBackend>(&self, engine: &mut VideoEngine<B>) -> ColourCache {
        let cache = Arc::new(Mutex::new(ColourTableCache::new(
            self.colour.clone(),
            self.manual,
        )));
        let shared = cache.clone();
        engine.set_colour(Box::new(move |time| {
            shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .table(time)
                .clone()
        }));
        let stabilisation = self.stabilisation.clone();
        engine.set_stabilisation(Box::new(move |time| {
            stabilisation.correction(time.seconds())
        }));
        engine.set_noise(NOISE_LEVEL);
        cache
    }
}

fn configuration(request: &Conversion<'_>, info: &ClipInfo) -> EngineConfiguration {
    EngineConfiguration {
        source: info.raster,
        output: output_size(info.raster, info.shape, request.output.size),
        scan: info.scan,
        ten_bit: request.output.codec == VideoCodec::Hevc,
        detail: request.output.detail,
        draft: false,
        remaster: request.clip.remaster,
    }
}

fn sampled(trim: Option<TrimRange>, sample_seconds: Option<u32>) -> Option<TrimRange> {
    let Some(length) = sample_seconds else {
        return trim;
    };
    let mut range = trim.unwrap_or_default();
    let limit = range.start.unwrap_or(0.0).max(0.0) + f64::from(length);
    range.end = Some(range.end.map_or(limit, |end| end.min(limit)));
    Some(range)
}

fn grid(
    window: &TrimWindow,
    total: Rational,
    period: Rational,
) -> Result<(Rational, Rational, u64), CoreError> {
    let count = (total.seconds() / period.seconds()).round() as i64;
    let mut kept = (0..count).filter(|&index| window.contains(period * Rational::integer(index)));
    let first = kept.next().ok_or(CoreError::NoFrames)?;
    let frames = kept.count() as u64 + 1;
    let start = period * Rational::integer(first);
    Ok((
        start,
        start + period * Rational::integer(frames as i64),
        frames,
    ))
}
