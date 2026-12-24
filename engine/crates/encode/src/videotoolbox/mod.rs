// SPDX-License-Identifier: AGPL-3.0-only

mod output;
mod pixels;
mod session;

use temperline_model::{
    EncodeConfig, EncodeError, EncodedSample, Encoder, EncoderInfo, OutputFrame,
};

use session::Session;

pub const HEVC_QUALITY: f32 = 0.65;
pub const H264_QUALITY: f32 = 0.7;

#[derive(Default)]
pub struct VideoToolboxEncoder {
    session: Option<Session>,
    configuration: Option<Vec<u8>>,
}

impl VideoToolboxEncoder {
    pub fn new() -> Self {
        Self::default()
    }

    fn active(&mut self) -> Result<&mut Session, EncodeError> {
        self.session
            .as_mut()
            .ok_or_else(|| failure("not configured"))
    }
}

impl Encoder for VideoToolboxEncoder {
    fn configure(&mut self, config: &EncodeConfig) -> Result<EncoderInfo, EncodeError> {
        self.session = None;
        self.configuration = None;
        let session = Session::new(config)?;
        let info = EncoderInfo {
            hardware: session.uses_hardware()?,
            codec: config.codec,
            ten_bit: config.ten_bit,
        };
        self.session = Some(session);
        Ok(info)
    }

    fn encode(&mut self, frame: &OutputFrame) -> Result<Vec<EncodedSample>, EncodeError> {
        let session = self.active()?;
        session.submit(frame)?;
        session.drain()
    }

    fn finish(&mut self) -> Result<Vec<EncodedSample>, EncodeError> {
        let session = self.active()?;
        let samples = session.complete().and_then(|()| session.drain())?;
        self.configuration = session.codec_configuration();
        self.session = None;
        Ok(samples)
    }

    fn codec_configuration(&self) -> Option<Vec<u8>> {
        match &self.session {
            Some(session) => session.codec_configuration(),
            None => self.configuration.clone(),
        }
    }
}

fn failure(message: impl Into<String>) -> EncodeError {
    EncodeError(message.into())
}

fn check(status: i32, operation: &str) -> Result<(), EncodeError> {
    if status == 0 {
        Ok(())
    } else {
        Err(failure(format!("{operation} returned status {status}")))
    }
}
