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

/// Samples folded into one slot of the cached waveform table.
pub const BUCKET: usize = 256;

/// One column of a waveform: the raw extremes and power of the frames it covers.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Col {
    pub min: f32,
    pub max: f32,
    pub rms: f32,
}

/// Cached min, max and RMS of a signal, one slot per `BUCKET` samples.
pub struct Wave {
    min: Vec<f32>,
    max: Vec<f32>,
    rms: Vec<f32>,
    /// Loudest sample of the signal: the height a lane is scaled to.
    pub peak: f32,
}

pub struct Clip {
    /// Interleaved f32 in [-1, 1]: stereo for a song or a stem, mono for one channel lane.
    pub samples: Arc<Vec<f32>>,
    /// Channels packed in `samples`.
    pub channels: usize,
    /// Channels the file had before the stereo downmix (6 for 5.1, 2 for stereo).
    pub source_channels: usize,
    pub sample_rate: u32,
    /// Cached extremes and power of `samples`, for the waveform.
    pub wave: Arc<Wave>,
    /// The waveform of each source channel, for the per-channel lanes.
    pub chan_waves: Vec<Arc<Wave>>,
    /// Each source channel as its own mono track, kept only for surround files.
    pub chan_samples: Vec<Arc<Vec<f32>>>,
}

impl Wave {
    /// Folds every bucket of `samples` in a single pass.
    pub fn of(samples: &[f32], channels: usize, pick: Option<usize>) -> Self {
        let channels = channels.max(1);
        let frames = samples.len() / channels;
        let mut wave = Self {
            min: Vec::new(),
            max: Vec::new(),
            rms: Vec::new(),
            peak: 0.0,
        };
        if frames == 0 {
            return wave;
        }
        let buckets = frames.div_ceil(BUCKET);
        wave.min.reserve(buckets);
        wave.max.reserve(buckets);
        wave.rms.reserve(buckets);
        for b in 0..buckets {
            let col = Self::scan(
                samples,
                channels,
                pick,
                b * BUCKET,
                ((b + 1) * BUCKET).min(frames),
            );
            wave.min.push(col.min);
            wave.max.push(col.max);
            wave.rms.push(col.rms);
        }
        wave.peak = wave
            .min
            .iter()
            .zip(&wave.max)
            .fold(0.0f32, |m, (lo, hi)| m.max(lo.abs()).max(hi.abs()));
        wave
    }

    pub fn len(&self) -> usize {
        self.min.len()
    }

    pub fn is_empty(&self) -> bool {
        self.min.is_empty()
    }

    /// The frames `f0..f1` folded into a column, reading every sample.
    pub fn scan(
        samples: &[f32],
        channels: usize,
        pick: Option<usize>,
        f0: usize,
        f1: usize,
    ) -> Col {
        let channels = channels.max(1);
        let frames = samples.len() / channels;
        let mut col = Col::default();
        let mut squares = 0.0f64;
        let mut count = 0usize;
        for i in f0.min(frames)..f1.min(frames) {
            let frame = &samples[i * channels..i * channels + channels];
            let picked: &[f32] = match pick {
                Some(c) => frame.get(c).map_or(&[], std::slice::from_ref),
                None => frame,
            };
            let Some(&first) = picked.first() else {
                continue;
            };
            let (lo, hi) = picked
                .iter()
                .fold((first, first), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
            if count == 0 {
                (col.min, col.max) = (lo, hi);
            } else {
                col.min = col.min.min(lo);
                col.max = col.max.max(hi);
            }
            for v in picked {
                squares += (*v as f64) * (*v as f64);
                count += 1;
            }
        }
        if count > 0 {
            col.rms = (squares / count as f64).sqrt() as f32;
        }
        col
    }

    /// The buckets covering frames `a..b` folded into a column.
    pub fn fold(&self, a: usize, b: usize) -> Col {
        let (i0, i1) = (
            (a / BUCKET).min(self.len()),
            b.div_ceil(BUCKET).min(self.len()),
        );
        let mut col = Col::default();
        let mut squares = 0.0f64;
        let mut n = 0usize;
        for i in i0..i1 {
            if n == 0 {
                (col.min, col.max) = (self.min[i], self.max[i]);
            } else {
                col.min = col.min.min(self.min[i]);
                col.max = col.max.max(self.max[i]);
            }
            squares += (self.rms[i] as f64) * (self.rms[i] as f64);
            n += 1;
        }
        if n > 0 {
            col.rms = (squares / n as f64).sqrt() as f32;
        }
        col
    }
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
            wave: self.wave.clone(),
            chan_waves: Vec::new(),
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
        let samples = Arc::new(samples);
        let wave = Arc::new(Wave::of(&samples, 2, None));
        Self {
            samples,
            channels: 2,
            source_channels: 2,
            sample_rate: rate,
            wave,
            chan_waves: Vec::new(),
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
        .map_err(|e| t!("formato no soportado (%{e})", e = e).to_string())?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or(t!("sin pista de audio"))?;
    let track_id = track.id;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .cloned()
        .ok_or(t!("códec sin parámetros de audio"))?;
    let dec_opts: AudioDecoderOptions = Default::default();
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&params, &dec_opts)
        .map_err(|e| t!("códec no soportado (%{e})", e = e).to_string())?;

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
            Err(e) => return Err(t!("error de decodificación (%{e})", e = e).to_string()),
        }
    }
    if channels == 0 || raw.is_empty() {
        return Err(t!("no se decodificó audio").to_string());
    }
    let mut out = Vec::with_capacity(raw.len() * 2 / channels);
    downmix(&mut out, &raw, channels);
    let wave = Arc::new(Wave::of(&out, 2, None));
    let chan_waves = if channels > 1 {
        (0..channels)
            .map(|c| Arc::new(Wave::of(&raw, channels, Some(c))))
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
        wave,
        chan_waves,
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

/// Scale that makes the loudest sample reach 1.0, for tests that check relative levels.
#[cfg(test)]
pub fn peaks(samples: &[f32], buckets: usize) -> Vec<f32> {
    peaks_of(samples, 2, None, buckets)
}

/// Peaks of the whole mix, or of one of `channels` interleaved channels.
#[cfg(test)]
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wave_keeps_the_true_extremes_and_power() {
        // one loud positive spike inside an otherwise quiet signal
        let mut samples = vec![-0.2f32; 10_000];
        samples[4_321] = 0.9;
        let wave = Wave::of(&samples, 1, None);
        assert_eq!(wave.peak, 0.9);
        assert_eq!(wave.len(), 10_000usize.div_ceil(BUCKET));
        let col = wave.fold(4_000, 4_500);
        assert_eq!(col.max, 0.9, "the spike survives the fold");
        assert_eq!(col.min, -0.2);
        assert!(col.rms > 0.0 && col.rms < 0.9);
    }

    #[test]
    fn a_wave_keeps_an_asymmetric_signal_asymmetric() {
        let samples: Vec<f32> = (0..1_000)
            .map(|i| if i % 2 == 0 { 0.5 } else { -0.1 })
            .collect();
        let col = Wave::scan(&samples, 1, None, 0, 1_000);
        assert_eq!(col.max, 0.5);
        assert_eq!(col.min, -0.1);
    }

    #[test]
    fn scanning_reads_every_sample_not_a_stride() {
        let mut samples = vec![0.0f32; 4_096];
        samples[1_003] = -0.7;
        let col = Wave::scan(&samples, 1, None, 1_000, 1_016);
        assert_eq!(col.min, -0.7, "a spike between strides still counts");
        assert_eq!(col.max, 0.0);
    }

    #[test]
    fn fold_and_scan_agree_inside_one_bucket() {
        let samples: Vec<f32> = (0..2 * BUCKET)
            .map(|i| (i as f32 * 0.37).sin() * 0.6)
            .collect();
        let wave = Wave::of(&samples, 1, None);
        let fold = wave.fold(0, BUCKET);
        let scan = Wave::scan(&samples, 1, None, 0, BUCKET);
        assert!((fold.min - scan.min).abs() < 1e-6);
        assert!((fold.max - scan.max).abs() < 1e-6);
        assert!((fold.rms - scan.rms).abs() < 1e-5);
    }

    #[test]
    fn silence_is_flat_and_free_of_nan() {
        let wave = Wave::of(&[], 2, None);
        assert!(wave.is_empty());
        assert_eq!(wave.peak, 0.0);
        let wave = Wave::of(&vec![0.0; 1_000], 2, None);
        assert_eq!(wave.fold(0, 1_000), Col::default());
    }
}

mod engine;
pub(crate) use engine::mix_gains;
pub use engine::{Engine, VoiceSpec};
