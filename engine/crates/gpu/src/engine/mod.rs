// SPDX-License-Identifier: AGPL-3.0-only

mod cleanup;
mod detail;
mod motion;
mod pending;
mod planes;
mod refine;
mod renderer;
mod scene;
mod window;

use std::collections::VecDeque;

use temperline_analysis::stabilisation::FrameCorrection;
use temperline_colour::ColourTable;
use temperline_model::{OutputFrame, Plane, Raster, Rational, ScanType, VideoFrame};

use cleanup::ColourCleanup;
use detail::DetailRecovery;
use motion::MotionWorkspace;
use planes::PlaneSet;
use renderer::{OutputRenderer, Queued};
use scene::SceneCutGate;
use window::{FieldUnit, FieldWindow};

use crate::{EngineConfiguration, EngineError, FilterBackend, PlaneKind};

type ColourProvider = Box<dyn Fn(Rational) -> ColourTable + Send>;
type StabilisationProvider = Box<dyn Fn(Rational) -> Option<FrameCorrection> + Send>;

#[derive(Debug, Clone, Copy)]
struct Selection {
    calmed: bool,
    steadied: bool,
    recovered: bool,
    uploaded: bool,
}

impl Selection {
    const OUTPUT: Self = Self {
        calmed: false,
        steadied: false,
        recovered: false,
        uploaded: false,
    };
}

pub struct VideoEngine<B: FilterBackend> {
    backend: B,
    configuration: EngineConfiguration,
    renderer: OutputRenderer<B::Image>,
    motion: MotionWorkspace<B::Image>,
    output: PlaneSet<B::Image>,
    upload: PlaneSet<B::Image>,
    cleanup: Option<ColourCleanup<B::Image>>,
    detail: Option<DetailRecovery<B::Image>>,
    window: FieldWindow<B::Image>,
    scene_cut: SceneCutGate,
    shot: u64,
    first_pass: usize,
    second_pass: usize,
    last: Option<(Selection, Rational)>,
    colour: ColourProvider,
    stabilisation: StabilisationProvider,
    pending: VecDeque<Queued<B::Pending>>,
}

impl<B: FilterBackend> VideoEngine<B> {
    pub fn new(mut backend: B, configuration: EngineConfiguration) -> Result<Self, EngineError> {
        configuration.validate()?;
        let Raster { width, height } = configuration.source;
        let field_step = if configuration.scan == ScanType::Progressive {
            1
        } else {
            2
        };
        let cleanup = configuration
            .remaster
            .then(|| ColourCleanup::new(&mut backend, width, height, field_step))
            .transpose()?;
        let detail = configuration
            .recovers_detail()
            .then(|| {
                DetailRecovery::new(
                    &mut backend,
                    configuration.source,
                    configuration.detail_raster(),
                )
            })
            .transpose()?;
        Ok(Self {
            renderer: OutputRenderer::new(&mut backend, configuration)?,
            motion: MotionWorkspace::new(&mut backend, width, height)?,
            output: PlaneSet::new(&mut backend, width, height)?,
            upload: PlaneSet::new(&mut backend, width, height)?,
            cleanup,
            detail,
            window: FieldWindow::new(),
            scene_cut: SceneCutGate::default(),
            shot: 0,
            first_pass: 0,
            second_pass: 0,
            last: None,
            colour: Box::new(|_| ColourTable::identity()),
            stabilisation: Box::new(|_| None),
            pending: VecDeque::new(),
            backend,
            configuration,
        })
    }

    pub fn configuration(&self) -> &EngineConfiguration {
        &self.configuration
    }

    pub fn set_colour(&mut self, provider: ColourProvider) {
        self.colour = provider;
    }

    pub fn set_stabilisation(&mut self, provider: StabilisationProvider) {
        self.stabilisation = provider;
    }

    pub fn set_noise(&mut self, level: f32) {
        self.renderer.noise = level;
    }

    pub async fn process(
        &mut self,
        frame: &VideoFrame,
        frame_period: Rational,
        limit: Option<Rational>,
    ) -> Result<Vec<OutputFrame>, EngineError> {
        self.fill(frame)?;
        let queued = if self.configuration.scan == ScanType::Progressive {
            vec![self.render_uploaded(frame.presentation_time)?]
        } else if self.configuration.draft {
            self.draft_fields(frame.presentation_time, frame_period, limit)?
        } else {
            self.append_fields(frame, frame_period)?;
            self.advance(false, limit)?
        };
        let depth = if self.configuration.draft || limit.is_some() {
            0
        } else {
            self.backend.pipeline_depth()
        };
        self.complete(queued, depth).await
    }

    pub async fn finish(
        &mut self,
        limit: Option<Rational>,
    ) -> Result<Vec<OutputFrame>, EngineError> {
        let queued = if self.configuration.scan == ScanType::Progressive {
            Vec::new()
        } else {
            self.advance(true, limit)?
        };
        let frames = self.complete(queued, 0).await;
        self.reset();
        frames
    }

    pub fn reset(&mut self) {
        self.pending.clear();
        self.window.clear();
        self.scene_cut = SceneCutGate::default();
        (self.first_pass, self.second_pass, self.shot) = (0, 0, 0);
    }

    pub async fn render_original(
        &mut self,
        frame: &VideoFrame,
    ) -> Result<OutputFrame, EngineError> {
        self.fill(frame)?;
        let queued = self.render_uploaded(frame.presentation_time)?;
        self.single(queued).await
    }

    pub async fn render_last_again(&mut self) -> Result<Option<OutputFrame>, EngineError> {
        let Some((selection, time)) = self.last else {
            return Ok(None);
        };
        let queued = self.render(selection, time)?;
        self.single(queued).await.map(Some)
    }

    fn fill(&mut self, frame: &VideoFrame) -> Result<(), EngineError> {
        let Raster { width, height } = self.configuration.source;
        let fits = |plane: &Plane, width: usize, height: usize| {
            plane.width == width && plane.height == height && plane.samples.len() == width * height
        };
        let chroma_fits = [&frame.cb, &frame.cr]
            .iter()
            .all(|plane| fits(plane, width / 2, height / 2));
        if !fits(&frame.luma, width, height) || !chroma_fits {
            return Err(EngineError::InvalidFrame);
        }
        let planes = [&frame.luma, &frame.cb, &frame.cr];
        for (plane, target) in planes.into_iter().zip(&mut self.upload.planes) {
            self.backend.upload(plane, target);
        }
        if let Some(cleanup) = &mut self.cleanup {
            cleanup.clean(&mut self.backend, &self.upload);
        }
        Ok(())
    }

    fn render_uploaded(&mut self, time: Rational) -> Result<Queued<B::Pending>, EngineError> {
        let calmed = self.cleanup.is_some();
        self.render(
            Selection {
                uploaded: true,
                calmed,
                ..Selection::OUTPUT
            },
            time,
        )
    }

    fn render(
        &mut self,
        selection: Selection,
        time: Rational,
    ) -> Result<Queued<B::Pending>, EngineError> {
        let base = if selection.uploaded {
            &self.upload
        } else {
            &self.output
        };
        let [mut luma, mut cb, mut cr] = base.refs();
        let mut size = self.configuration.source;
        if let Some(cleanup) = &self.cleanup {
            let replaced = match (selection.calmed, selection.steadied) {
                (true, _) => Some(&cleanup.calm),
                (_, true) => Some(&cleanup.steady),
                _ => None,
            };
            if let Some([first, second]) = replaced {
                (cb, cr) = (first, second);
            }
        }
        if let Some(detail) = self.detail.as_ref().filter(|_| selection.recovered) {
            luma = &detail.result;
            size = self.configuration.detail_raster();
        }
        self.renderer
            .set_table(&mut self.backend, (self.colour)(time));
        let correction = (self.stabilisation)(time);
        self.renderer
            .render(&mut self.backend, [luma, cb, cr], size, correction, time)
    }

    fn parities(&self) -> [usize; 2] {
        if self.configuration.scan == ScanType::TopFirst {
            [0, 1]
        } else {
            [1, 0]
        }
    }

    fn guess_into(
        backend: &mut B,
        upload: &PlaneSet<B::Image>,
        calm: Option<&[B::Image; 2]>,
        parity: usize,
        guess: &mut PlaneSet<B::Image>,
    ) {
        let [luma, mut cb, mut cr] = upload.refs();
        if let Some([first, second]) = calm {
            (cb, cr) = (first, second);
        }
        let kinds = [PlaneKind::Luma, PlaneKind::Chroma, PlaneKind::Chroma];
        for ((woven, kind), target) in [luma, cb, cr].into_iter().zip(kinds).zip(&mut guess.planes)
        {
            backend.spatial_guess(woven, parity, kind, target);
        }
    }

    fn draft_fields(
        &mut self,
        start: Rational,
        frame_period: Rational,
        limit: Option<Rational>,
    ) -> Result<Vec<Queued<B::Pending>>, EngineError> {
        let mut queued = Vec::with_capacity(2);
        for (order, parity) in (0..).zip(self.parities()) {
            let calm = self.cleanup.as_ref().map(|cleanup| &cleanup.calm);
            Self::guess_into(
                &mut self.backend,
                &self.upload,
                calm,
                parity,
                &mut self.output,
            );
            let time = start + frame_period * Rational::new(order, 2);
            self.last = Some((Selection::OUTPUT, time));
            queued.push(self.render(Selection::OUTPUT, time)?);
            if limit.is_some_and(|limit| time >= limit) {
                break;
            }
        }
        Ok(queued)
    }

    fn append_fields(
        &mut self,
        frame: &VideoFrame,
        frame_period: Rational,
    ) -> Result<(), EngineError> {
        for (order, parity) in (0..).zip(self.parities()) {
            if self.scene_cut.is_cut(&frame.luma, parity) {
                self.shot += 1;
            }
            let Raster { width, height } = self.configuration.source;
            let mut field = match self.window.recycled() {
                Some(field) => field,
                None => FieldUnit::new(&mut self.backend, width, height)?,
            };
            field.parity = parity;
            field.shot = self.shot;
            field.time = frame.presentation_time + frame_period * Rational::new(order, 2);
            let calm = self.cleanup.as_ref().map(|cleanup| &cleanup.calm);
            Self::guess_into(
                &mut self.backend,
                &self.upload,
                calm,
                parity,
                &mut field.guess.set,
            );
            field.guess.build_pyramid(&mut self.backend);
            self.window.append(field);
        }
        Ok(())
    }
}
