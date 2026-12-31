//! The Opus codec, in the shape the driver uses it.
//!
//! This is a thin layer over [`opus_pure`], which is written entirely in Rust,
//! so building the driver needs neither libopus nor a C compiler for it.

use opus_pure::{OpusDecoder, OpusEncoder, MAX_PACKET_BYTES};

pub use opus_pure::{Error, Result, SoftClip};

/// Channel layout of the audio given to an [`Encoder`] or taken from a [`Decoder`].
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Channels {
    /// One channel.
    Mono = 1,
    /// Two interleaved channels, left and right.
    Stereo = 2,
}

/// What an [`Encoder`] should favour.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Application {
    /// Intelligible speech.
    Voip,
    /// Faithful reproduction of any audio, music included.
    Audio,
    /// The lowest delay the codec allows.
    LowDelay,
}

impl From<Application> for opus_pure::Application {
    fn from(value: Application) -> Self {
        match value {
            Application::Voip => Self::Voip,
            Application::Audio => Self::Audio,
            Application::LowDelay => Self::RestrictedLowDelay,
        }
    }
}

/// Target bitrate of an [`Encoder`].
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Bitrate {
    /// A number of bits per second.
    Bits(i32),
    /// As many bits as a packet can hold.
    Max,
    /// A rate suited to the sample rate, channels and length of each frame.
    Auto,
}

/// An Opus encoder and its state.
#[derive(Debug)]
pub struct Encoder {
    inner: OpusEncoder,
    application: Application,
    bitrate: Bitrate,
}

impl Encoder {
    /// Creates an encoder for audio at `sample_rate`.
    ///
    /// # Errors
    ///
    /// Fails for a sample rate Opus does not support.
    pub fn new(sample_rate: u32, channels: Channels, application: Application) -> Result<Self> {
        let sample_rate = rate(sample_rate)?;

        Ok(Self {
            inner: OpusEncoder::new(sample_rate, channels as usize, application.into())?,
            application,
            bitrate: Bitrate::Auto,
        })
    }

    /// Encodes one frame of interleaved audio, returning the length of the packet
    /// written to `output`.
    ///
    /// # Errors
    ///
    /// Fails if `input` is not one of the frame lengths of Opus, or `output`
    /// cannot hold any packet.
    pub fn encode_float(&mut self, input: &[f32], output: &mut [u8]) -> Result<usize> {
        let frame = input.len() / self.inner.channels();
        self.inner.bitrate_bps = self.bits_per_second(frame, output.len());
        self.inner.encode(input, frame, output)
    }

    /// The rate for a frame of `frame` samples per channel. These are the rules of
    /// libopus, whose settings depend on the frame length.
    fn bits_per_second(&self, frame: usize, space: usize) -> i32 {
        let rate = self.inner.sample_rate() as usize;
        let bits = match self.bitrate {
            Bitrate::Bits(bits) => return bits,
            Bitrate::Max => space.min(MAX_PACKET_BYTES) * 8 * rate / frame.max(1),
            Bitrate::Auto => 60 * rate / frame.max(1) + rate * self.inner.channels(),
        };

        i32::try_from(bits).unwrap_or(i32::MAX)
    }

    /// Sets the target bitrate from the next frame on.
    ///
    /// # Errors
    ///
    /// Fails for a rate of zero bits or fewer.
    pub fn set_bitrate(&mut self, bitrate: Bitrate) -> Result<()> {
        if matches!(bitrate, Bitrate::Bits(..=0)) {
            return Err(Error::InvalidArgument("bitrate must be positive"));
        }
        self.bitrate = bitrate;

        Ok(())
    }

    /// The target bitrate, as it was set.
    #[must_use]
    pub fn bitrate(&self) -> Bitrate {
        self.bitrate
    }

    /// What this encoder was created to favour.
    #[must_use]
    pub fn application(&self) -> Application {
        self.application
    }

    /// The sample rate this encoder was created for.
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.inner.sample_rate().unsigned_abs()
    }

    /// Whether packets vary in size.
    #[must_use]
    pub fn vbr(&self) -> bool {
        self.inner.rate_control != opus_pure::RateControl::Cbr
    }
}

/// An Opus decoder and its state.
#[derive(Debug)]
pub struct Decoder {
    inner: OpusDecoder,
}

impl Decoder {
    /// Creates a decoder which outputs audio at `sample_rate`.
    ///
    /// # Errors
    ///
    /// Fails for a sample rate Opus does not support.
    pub fn new(sample_rate: u32, channels: Channels) -> Result<Self> {
        let inner = OpusDecoder::new(rate(sample_rate)?, channels as usize)?;

        Ok(Self { inner })
    }

    /// Decodes a packet to interleaved 16-bit audio, returning the number of
    /// samples per channel.
    ///
    /// An empty packet stands for one that was lost, and fills `output` with
    /// audio to conceal it.
    ///
    /// # Errors
    ///
    /// Fails with [`Error::BufferTooSmall`] if `output` cannot hold the packet's
    /// audio, and for packets which are not valid Opus.
    pub fn decode(&mut self, packet: &[u8], output: &mut [i16]) -> Result<usize> {
        let space = output.len() / self.inner.channels();
        self.inner.decode_s16(packet, space, output)
    }

    /// Decodes a packet as [`Self::decode`] does, to float audio.
    ///
    /// # Errors
    ///
    /// As [`Self::decode`].
    pub fn decode_float(&mut self, packet: &[u8], output: &mut [f32]) -> Result<usize> {
        let space = output.len() / self.inner.channels();
        self.inner.decode(packet, space, output)
    }

    /// Forgets all earlier packets, ready for an unrelated stream.
    ///
    /// # Errors
    ///
    /// Fails if the codec cannot be set up again.
    pub fn reset_state(&mut self) -> Result<()> {
        self.inner.reset_state()
    }
}

/// Counts the samples per channel in a packet, without decoding it.
///
/// # Errors
///
/// Fails for packets which are not valid Opus.
pub fn packet_samples(packet: &[u8], sample_rate: u32) -> Result<usize> {
    opus_pure::packet::samples(packet, rate(sample_rate)?)
}

fn rate(sample_rate: u32) -> Result<i32> {
    i32::try_from(sample_rate).map_err(|_| Error::InvalidArgument("sample rate is too high"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::{MONO_FRAME_SIZE, SAMPLE_RATE, SILENT_FRAME, STEREO_FRAME_SIZE};

    /// One frame of a quiet stereo tone, louder on the left.
    fn tone(frame: usize) -> Vec<f32> {
        (0..MONO_FRAME_SIZE)
            .flat_map(|i| {
                let t = (frame * MONO_FRAME_SIZE + i) as f32 / SAMPLE_RATE as f32;
                let x = (t * 440.0 * std::f32::consts::TAU).sin();
                [x * 0.4, x * 0.1]
            })
            .collect()
    }

    fn encoder(bitrate: Bitrate) -> Encoder {
        let mut encoder = Encoder::new(SAMPLE_RATE, Channels::Stereo, Application::Audio).unwrap();
        encoder.set_bitrate(bitrate).unwrap();
        encoder
    }

    fn encode(encoder: &mut Encoder, frame: usize) -> Vec<u8> {
        let mut packet = vec![0; 1400];
        let len = encoder.encode_float(&tone(frame), &mut packet).unwrap();
        packet.truncate(len);
        packet
    }

    fn energy(samples: &[f32], channel: usize) -> f32 {
        samples.iter().skip(channel).step_by(2).map(|x| x * x).sum()
    }

    #[test]
    fn audio_survives_with_its_channels_in_place() {
        let mut encoder = encoder(Bitrate::Bits(128_000));
        let mut decoder = Decoder::new(SAMPLE_RATE, Channels::Stereo).unwrap();
        let mut out = vec![0.0; STEREO_FRAME_SIZE];
        for frame in 0..20 {
            let packet = encode(&mut encoder, frame);
            assert_eq!(
                packet_samples(&packet, SAMPLE_RATE).unwrap(),
                MONO_FRAME_SIZE
            );
            assert_eq!(
                decoder.decode_float(&packet, &mut out).unwrap(),
                MONO_FRAME_SIZE
            );
        }
        let (left, right) = (energy(&out, 0), energy(&out, 1));
        assert!((left / energy(&tone(0), 0) - 1.0).abs() < 0.1, "{left}");
        assert!((left / right - 16.0).abs() < 2.0, "{left} {right}");
    }

    // `SsrcState` and the Symphonia decoder grow their buffers on this error.
    #[test]
    fn a_small_buffer_is_told_apart_and_can_be_retried() {
        let packet = encode(&mut encoder(Bitrate::Auto), 0);
        let mut decoder = Decoder::new(SAMPLE_RATE, Channels::Stereo).unwrap();
        let half = STEREO_FRAME_SIZE / 2;
        let error = decoder.decode(&packet, &mut vec![0; half]).unwrap_err();
        assert!(matches!(error, Error::BufferTooSmall { .. }), "{error:?}");
        let error = decoder
            .decode_float(&packet, &mut vec![0.0; half])
            .unwrap_err();
        assert!(matches!(error, Error::BufferTooSmall { .. }), "{error:?}");
        let len = decoder.decode(&packet, &mut vec![0; STEREO_FRAME_SIZE]);
        assert_eq!(len.unwrap(), MONO_FRAME_SIZE);
    }

    #[test]
    fn a_lost_packet_is_concealed_for_the_whole_buffer() {
        let mut encoder = encoder(Bitrate::Bits(128_000));
        let mut decoder = Decoder::new(SAMPLE_RATE, Channels::Stereo).unwrap();
        // 20, 40, 60 and 120 ms, as `PacketDecodeSize` asks, before any packet too.
        for frames in [1, 2, 3, 6] {
            let mut out = vec![0; STEREO_FRAME_SIZE * frames];
            assert_eq!(
                decoder.decode(&[], &mut out).unwrap(),
                MONO_FRAME_SIZE * frames
            );
        }
        let mut out = vec![0; STEREO_FRAME_SIZE];
        for frame in 0..5 {
            decoder
                .decode(&encode(&mut encoder, frame), &mut out)
                .unwrap();
        }
        assert_eq!(decoder.decode(&[], &mut out).unwrap(), MONO_FRAME_SIZE);
        assert!(out.iter().any(|x| x.abs() > 1_000));
    }

    #[test]
    fn discords_silent_frame_is_silence() {
        let mut out = vec![1; STEREO_FRAME_SIZE];
        let mut decoder = Decoder::new(SAMPLE_RATE, Channels::Stereo).unwrap();
        assert_eq!(
            packet_samples(&SILENT_FRAME, SAMPLE_RATE).unwrap(),
            MONO_FRAME_SIZE
        );
        assert_eq!(
            decoder.decode(&SILENT_FRAME, &mut out).unwrap(),
            MONO_FRAME_SIZE
        );
        assert!(out.iter().all(|x| *x == 0));
    }

    #[test]
    fn packets_follow_the_bitrate() {
        let size = |bitrate| {
            let mut encoder = encoder(bitrate);
            (0..50)
                .map(|frame| encode(&mut encoder, frame).len())
                .sum::<usize>()
                * 8
        };
        for bits in [32_000, 128_000] {
            let sent = size(Bitrate::Bits(bits)) as f32 / bits as f32;
            assert!((0.8..1.2).contains(&sent), "{bits}: {sent}");
        }
        assert!(size(Bitrate::Max) > size(Bitrate::Auto));
        assert!(encoder(Bitrate::Auto)
            .set_bitrate(Bitrate::Bits(0))
            .is_err());
    }

    #[test]
    fn nonsense_is_an_error() {
        assert!(Encoder::new(44_100, Channels::Stereo, Application::Audio).is_err());
        assert!(Decoder::new(u32::MAX, Channels::Mono).is_err());
        assert!(packet_samples(&[], SAMPLE_RATE).is_err());
        let mut out = [0; STEREO_FRAME_SIZE];
        let mut decoder = Decoder::new(SAMPLE_RATE, Channels::Stereo).unwrap();
        assert!(decoder.decode(&[0xff, 0x41, 0x0b], &mut out).is_err());
    }
}
