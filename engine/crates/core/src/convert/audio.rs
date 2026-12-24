// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::{AudioPacket, Rational};
use temperline_mp4::{AudioTrack, MovieWriter, Sink};

use crate::sequence::AudioSequence;
use crate::{CoreError, Recording};

pub(crate) struct AudioFeed {
    sequence: Option<AudioSequence>,
    held: Option<AudioPacket>,
    start: Rational,
    limit: Rational,
}

impl AudioFeed {
    pub(crate) fn new(
        recording: &Recording,
        start: Rational,
        limit: Rational,
    ) -> Result<Self, CoreError> {
        let sequence = recording
            .info()
            .audio
            .map(|_| AudioSequence::new(recording))
            .transpose()?;
        let mut feed = Self {
            sequence,
            held: None,
            start,
            limit,
        };
        feed.advance()?;
        Ok(feed)
    }

    pub(crate) fn track(&self) -> Option<AudioTrack> {
        let packet = self.held.as_ref()?;
        Some(AudioTrack {
            info: packet.info,
            first_packet: packet.data.clone(),
        })
    }

    pub(crate) fn feed<S: Sink>(
        &mut self,
        writer: &mut MovieWriter<S>,
        until: Option<Rational>,
    ) -> Result<(), CoreError> {
        while self
            .held
            .as_ref()
            .is_some_and(|packet| until.is_none_or(|until| packet.time < until))
        {
            if let Some(packet) = self.held.take() {
                writer.add_audio(packet)?;
            }
            self.advance()?;
        }
        Ok(())
    }

    fn advance(&mut self) -> Result<(), CoreError> {
        self.held = None;
        let Some(sequence) = self.sequence.as_mut() else {
            return Ok(());
        };
        while let Some(mut packet) = sequence.next_packet()? {
            if self.start > Rational::ZERO && packet.end() <= self.start {
                continue;
            }
            if packet.time >= self.limit {
                break;
            }
            packet.time = packet.time - self.start;
            self.held = Some(packet);
            return Ok(());
        }
        self.sequence = None;
        Ok(())
    }
}
