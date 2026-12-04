//! Decoding (symphonia), waveform peaks, and pitch-preserving playback with cpal + Signalsmith Stretch.

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, mpsc};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, StreamConfig};
use signalsmith_stretch::Stretch;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

/// Waveform buckets drawn per song.
pub const PEAKS: usize = 1400;

pub struct Clip {
    /// Interleaved f32 in [-1, 1]: stereo for a song or a stem, mono for one channel lane.
    pub samples: Arc<Vec<f32>>,
    /// Channels packed in `samples`.
    pub channels: usize,
    /// Channels the file had before the stereo downmix (6 for 5.1, 2 for stereo).
    pub source_channels: usize,
    pub sample_rate: u32,
    pub peaks: Vec<f32>,
    /// Multiplier that brings a quiet master up to full height when the waveform is drawn.
    pub gain: f32,
    /// Peaks of each source channel, for the Normal mode lanes.
    pub chan_peaks: Vec<Vec<f32>>,
    /// Each source channel as its own mono track, kept only for surround files.
    pub chan_samples: Vec<Arc<Vec<f32>>>,
}

impl Clip {
    pub fn frames(&self) -> usize {
        self.samples.len() / self.channels.max(1)
    }

    /// A second handle on the same samples, without the per-channel tables.
    pub fn shared(&self) -> Self {
        Self {
            samples: self.samples.clone(),
            channels: self.channels,
            source_channels: self.source_channels,
            sample_rate: self.sample_rate,
            peaks: self.peaks.clone(),
            gain: self.gain,
            chan_peaks: Vec::new(),
            chan_samples: Vec::new(),
        }
    }

    pub fn secs(&self) -> f64 {
        self.frames() as f64 / self.sample_rate as f64
    }

    /// A short in-memory tone, for the `--scene demo` snapshot and headless checks.
    pub fn synthetic(secs: f64) -> Self {
        let rate = 44_100u32;
        let frames = (secs * rate as f64) as usize;
        let mut samples = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let t = i as f64 / rate as f64;
            let hz = 220.0 + 180.0 * (t * 0.7).sin();
            let swell = (t * 1.3).sin().abs() * 0.6 + 0.35;
            let v = ((t * hz * std::f64::consts::TAU).sin() * swell * 0.5) as f32;
            samples.push(v);
            samples.push(v * 0.85);
        }
        let gain = gain(&samples);
        let peaks = peaks(&samples, PEAKS);
        Self {
            samples: Arc::new(samples),
            channels: 2,
            source_channels: 2,
            sample_rate: rate,
            peaks,
            gain,
            chan_peaks: Vec::new(),
            chan_samples: Vec::new(),
        }
    }
}

/// Decode the first audio track of `path` as stereo f32.
pub fn load(path: &Path) -> Result<Clip, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("no se pudo abrir ({e})"))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let fmt_opts: FormatOptions = Default::default();
    let meta_opts: MetadataOptions = Default::default();
    let mut format = symphonia::default::get_probe()
        .probe(&hint, mss, fmt_opts, meta_opts)
        .map_err(|e| format!("formato no soportado ({e})"))?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or("sin pista de audio")?;
    let track_id = track.id;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .cloned()
        .ok_or("códec sin parámetros de audio")?;
    let dec_opts: AudioDecoderOptions = Default::default();
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&params, &dec_opts)
        .map_err(|e| format!("códec no soportado ({e})"))?;

    let mut raw: Vec<f32> = Vec::new();
    let mut buf: Vec<f32> = Vec::new();
    let (mut channels, mut sample_rate) = (0usize, 0u32);
    while let Some(packet) = format.next_packet().map_err(|e| e.to_string())? {
        if packet.track_id != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(decoded) => {
                if channels == 0 {
                    let spec = decoded.spec();
                    sample_rate = spec.rate();
                    channels = spec.channels().count();
                }
                buf.resize(decoded.samples_interleaved(), 0.0);
                decoded.copy_to_slice_interleaved(&mut buf);
                raw.extend_from_slice(&buf);
            }
            Err(Error::DecodeError(_)) => continue,
            Err(e) => return Err(format!("error de decodificación ({e})")),
        }
    }
    if channels == 0 || raw.is_empty() {
        return Err("no se decodificó audio".into());
    }
    let mut out = Vec::with_capacity(raw.len() * 2 / channels);
    downmix(&mut out, &raw, channels);
    let gain = gain(&out);
    let peaks = peaks(&out, PEAKS);
    let chan_peaks = if channels > 1 {
        (0..channels)
            .map(|c| peaks_of(&raw, channels, Some(c), PEAKS))
            .collect()
    } else {
        Vec::new()
    };
    let chan_samples = if channels > 2 {
        (0..channels)
            .map(|c| Arc::new(pick_channel(&raw, channels, c)))
            .collect()
    } else {
        Vec::new()
    };
    Ok(Clip {
        samples: Arc::new(out),
        channels: 2,
        source_channels: channels,
        sample_rate,
        peaks,
        gain,
        chan_peaks,
        chan_samples,
    })
}

/// Stereo downmix of an interleaved file. A 5.1 file keeps its centre, LFE and
/// surrounds: dropping them used to lose most of a film mix.
fn downmix(out: &mut Vec<f32>, interleaved: &[f32], channels: usize) {
    if channels == 0 {
        return;
    }
    for frame in interleaved.chunks_exact(channels) {
        let (mut l, mut r) = (frame[0], frame.get(1).copied().unwrap_or(frame[0]));
        for (c, s) in frame.iter().enumerate().skip(2) {
            let (to_l, to_r) = match c {
                2 => (
                    std::f32::consts::FRAC_1_SQRT_2,
                    std::f32::consts::FRAC_1_SQRT_2,
                ), // centre
                3 => (0.5, 0.5),                                           // LFE
                _ if c % 2 == 0 => (std::f32::consts::FRAC_1_SQRT_2, 0.0), // left surround
                _ => (0.0, std::f32::consts::FRAC_1_SQRT_2),               // right surround
            };
            l += s * to_l;
            r += s * to_r;
        }
        out.push(l);
        out.push(r);
    }
}

fn pick_channel(interleaved: &[f32], channels: usize, pick: usize) -> Vec<f32> {
    interleaved
        .iter()
        .skip(pick)
        .step_by(channels)
        .copied()
        .collect()
}

/// Scale that makes the loudest sample reach 1.0, so a quiet master still draws a tall waveform.
pub fn gain(samples: &[f32]) -> f32 {
    let loudest = samples.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    if loudest > 0.001 {
        (1.0 / loudest).min(20.0)
    } else {
        1.0
    }
}

pub fn peaks(samples: &[f32], buckets: usize) -> Vec<f32> {
    peaks_of(samples, 2, None, buckets)
}

/// Peaks of the whole mix, or of one of `channels` interleaved channels.
fn peaks_of(samples: &[f32], channels: usize, pick: Option<usize>, buckets: usize) -> Vec<f32> {
    let channels = channels.max(1);
    let frames = samples.len() / channels;
    if frames == 0 || buckets == 0 {
        return Vec::new();
    }
    let mut out: Vec<f32> = (0..buckets)
        .map(|b| {
            let start = b * frames / buckets;
            let end = (((b + 1) * frames / buckets).max(start + 1)).min(frames);
            let mut peak = 0.0f32;
            for i in start..end {
                let base = i * channels;
                if let Some(c) = pick {
                    peak = peak.max(samples[base + c].abs());
                } else {
                    for s in &samples[base..base + channels] {
                        peak = peak.max(s.abs());
                    }
                }
            }
            peak.min(1.0)
        })
        .collect();
    // quiet recordings should still draw a readable shape
    let loudest = out.iter().copied().fold(0.0f32, f32::max);
    if loudest > 0.001 {
        for p in &mut out {
            *p = (*p / loudest).min(1.0);
        }
    }
    out
}

mod engine;

pub(crate) use engine::mix_gains;
pub use engine::{Engine, VoiceSpec};
