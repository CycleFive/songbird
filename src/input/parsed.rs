use symphonia::core::{
    codecs::audio::AudioDecoder,
    errors::{seek_error, Error, Result, SeekErrorKind},
    formats::{well_known::FORMAT_ID_MKV, FormatReader, SeekMode, SeekTo, SeekedTo},
};

/// An audio file which has had its headers parsed and decoder state built.
pub struct Parsed {
    /// Audio packet, seeking, and state access for all tracks in a file.
    ///
    /// This may be used to access packets one at a time from the input file.
    /// Additionally, this exposes container-level and per track metadata which
    /// have been extracted.
    pub format_reader: Box<dyn FormatReader>,

    /// Decoder state for the chosen track.
    pub decoder: Box<dyn AudioDecoder>,

    /// The chosen track's ID.
    ///
    /// This is required to identify the correct packet stream inside the container.
    pub track_id: u32,

    /// Whether the contained format supports arbitrary seeking.
    ///
    /// If set to false, Songbird will attempt to recreate the input if
    /// it must seek backwards.
    pub supports_backseek: bool,
}

impl Parsed {
    /// Moves to `to`.
    ///
    /// Symphonia 0.6's Matroska and WebM reader jumps to a cue point even in a
    /// source that cannot jump, which fails and leaves the reader unusable. 0.5
    /// read up to it instead, and so does this.
    pub(crate) fn seek(&mut self, to: SeekTo) -> Result<SeekedTo> {
        if !self.supports_backseek && self.format_reader.format_info().format == FORMAT_ID_MKV {
            self.read_up_to(&to)
        } else {
            self.format_reader.seek(SeekMode::Accurate, to)
        }
    }

    /// Drops packets until the next one is at `to`.
    fn read_up_to(&mut self, to: &SeekTo) -> Result<SeekedTo> {
        let track_id = self.track_id;
        let time_base = self
            .format_reader
            .tracks()
            .iter()
            .find(|track| track.id == track_id)
            .and_then(|track| track.time_base);
        let required_ts = match *to {
            SeekTo::Timestamp { ts, .. } => Some(ts),
            SeekTo::Time { time, .. } => time_base.and_then(|base| base.calc_timestamp(time)),
        };
        let Some(required_ts) = required_ts else {
            return seek_error(SeekErrorKind::OutOfRange);
        };

        let mut first = true;
        while let Some(packet) = self.format_reader.next_packet()? {
            if packet.track_id != track_id {
                continue;
            }
            let end = packet
                .pts
                .checked_add(packet.dur)
                .ok_or(Error::SeekError(SeekErrorKind::OutOfRange))?;
            // Already further than one packet past it: that would be going back.
            if first && packet.pts > required_ts.saturating_add(packet.dur) {
                return seek_error(SeekErrorKind::ForwardOnly);
            }
            first = false;
            if end >= required_ts {
                return Ok(SeekedTo {
                    track_id,
                    required_ts,
                    actual_ts: end,
                });
            }
        }
        seek_error(SeekErrorKind::OutOfRange)
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        constants::test_data::FILE_WEBM_CUES_FIRST_TARGET,
        input::{
            codecs::{get_codec_registry, get_probe},
            AudioStream,
            LiveInput,
            Parsed,
        },
    };
    use std::fs::File;
    use symphonia::core::{
        formats::SeekTo,
        io::ReadOnlySource,
        units::{Time, Timestamp},
    };

    /// A WebM file as it comes over HTTP: there is no going back in it, nor
    /// jumping ahead. Its cues come first, as in YouTube's.
    fn forward_only_webm() -> Parsed {
        let input = Box::new(ReadOnlySource::new(
            File::open(FILE_WEBM_CUES_FIRST_TARGET).unwrap(),
        ));
        let live = LiveInput::Raw(AudioStream { input });
        match live.promote(get_codec_registry(), get_probe()) {
            Ok(LiveInput::Parsed(parsed)) => parsed,
            _ => panic!("the file should parse"),
        }
    }

    fn seconds(parsed: &Parsed, ts: Timestamp) -> f64 {
        let tracks = parsed.format_reader.tracks();
        let track = tracks.iter().find(|t| t.id == parsed.track_id).unwrap();
        let time = track.time_base.unwrap().calc_time(ts).unwrap();
        time.as_secs_f64()
    }

    fn seek_to(parsed: &mut Parsed, time: f64) -> Option<f64> {
        let to = SeekTo::Time {
            time: Time::try_from_secs_f64(time).unwrap(),
            track_id: Some(parsed.track_id),
        };
        let landed = parsed.seek(to).ok()?.actual_ts;
        Some(seconds(parsed, landed))
    }

    #[test]
    fn a_forward_only_webm_seeks_forward() {
        let mut parsed = forward_only_webm();
        // Far ahead, then a little further within the same cluster.
        for target in [22.0, 22.5, 24.0] {
            let landed = seek_to(&mut parsed, target).expect("a seek forward works");
            assert!((landed - target).abs() < 0.1, "{landed} is not {target}");
            let packet = parsed.format_reader.next_packet().unwrap().unwrap();
            let next = seconds(&parsed, packet.pts);
            assert!((next - target).abs() < 0.1, "plays on from {next}");
        }
    }

    #[test]
    fn a_forward_only_webm_does_not_seek_back_or_past_its_end() {
        let mut parsed = forward_only_webm();
        seek_to(&mut parsed, 30.0).unwrap();
        assert_eq!(seek_to(&mut parsed, 10.0), None);
        assert_eq!(seek_to(&mut forward_only_webm(), 100_000.0), None);
    }
}
