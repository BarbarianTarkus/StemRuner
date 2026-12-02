//! Decoding (symphonia), waveform peaks, and pitch-preserving playback with cpal + Signalsmith Stretch.

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{mpsc, Arc};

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
    /// Stereo interleaved f32 in [-1, 1].
    pub samples: Arc<Vec<f32>>,
    pub sample_rate: u32,
    pub peaks: Vec<f32>,
    /// Multiplier that brings a quiet master up to full height when the waveform is drawn.
    pub gain: f32,
}

impl Clip {
    pub fn frames(&self) -> usize {
        self.samples.len() / 2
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
        Self { samples: Arc::new(samples), sample_rate: rate, peaks, gain }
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
    let track = format.default_track(TrackType::Audio).ok_or("sin pista de audio")?;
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

    let mut out: Vec<f32> = Vec::new();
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
                to_stereo(&mut out, &buf, channels);
            }
            Err(Error::DecodeError(_)) => continue,
            Err(e) => return Err(format!("error de decodificación ({e})")),
        }
    }
    if channels == 0 || out.is_empty() {
        return Err("no se decodificó audio".into());
    }
    let gain = gain(&out);
    let peaks = peaks(&out, PEAKS);
    Ok(Clip { samples: Arc::new(out), sample_rate, peaks, gain })
}

fn to_stereo(out: &mut Vec<f32>, interleaved: &[f32], channels: usize) {
    if channels == 0 {
        return;
    }
    if channels == 1 {
        for s in interleaved {
            out.push(*s);
            out.push(*s);
        }
        return;
    }
    for frame in interleaved.chunks_exact(channels) {
        out.push(frame[0]);
        out.push(frame[1]);
    }
}

/// Scale that makes the loudest sample reach 1.0, so a quiet master still draws a tall waveform.
pub fn gain(samples: &[f32]) -> f32 {
    let loudest = samples.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    if loudest > 0.001 { (1.0 / loudest).min(20.0) } else { 1.0 }
}

pub fn peaks(samples: &[f32], buckets: usize) -> Vec<f32> {
    let frames = samples.len() / 2;
    if frames == 0 || buckets == 0 {
        return Vec::new();
    }
    let mut out: Vec<f32> = (0..buckets)
        .map(|b| {
            let start = b * frames / buckets;
            let end = (((b + 1) * frames / buckets).max(start + 1)).min(frames);
            let mut peak = 0.0f32;
            for i in start..end {
                peak = peak.max(samples[i * 2].abs()).max(samples[i * 2 + 1].abs());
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

struct Shared {
    pos: AtomicU64,
    playing: AtomicBool,
    ended: AtomicBool,
    rate: AtomicU32,
}

enum Cmd {
    Play(bool),
    Seek(f64),
    Speed(f32),
    Region(Option<(f64, f64)>),
    Gap(f32),
}

struct Voice {
    samples: Arc<Vec<f32>>,
    frames: usize,
    /// Sample rate of the clip (seconds ↔ frames), not the playback speed.
    sample_rate: u32,
    pos: usize,
    rate: f32,
    playing: bool,
    ended: bool,
    region: Option<(usize, usize)>,
    /// Silence in seconds between the end of the loop and its restart.
    gap: f32,
    /// Seconds of that silence still to play.
    wait: f32,
    stretch: Stretch,
    input: Vec<f32>,
}

impl Voice {
    fn apply(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Play(on) => {
                if on && self.pos >= self.frames {
                    self.pos = self.region.map_or(0, |r| r.0);
                }
                self.playing = on;
                if on {
                    self.ended = false;
                }
            }
            Cmd::Seek(secs) => {
                let frame = (secs.max(0.0) * self.sample_rate as f64) as usize;
                self.pos = frame.min(self.frames);
                self.stretch.reset();
                self.ended = false;
            }
            Cmd::Speed(speed) => self.rate = speed.clamp(0.25, 2.0),
            Cmd::Gap(secs) => {
                self.gap = secs.clamp(0.0, 30.0);
                self.wait = 0.0;
            }
            Cmd::Region(region) => {
                self.region = region.and_then(|(a, b)| {
                    let a = (a.max(0.0) * self.sample_rate as f64) as usize;
                    let b = (b.max(0.0) * self.sample_rate as f64) as usize;
                    (b > a && a < self.frames).then_some((a, b.min(self.frames)))
                });
            }
        }
    }

    fn render(&mut self, out: &mut [f32]) {
        if !self.playing || self.frames == 0 {
            out.fill(0.0);
            return;
        }
        if self.wait > 0.0 {
            // the loop rests: silence until the gap is over, then A again
            self.wait -= out.len() as f32 / 2.0 / self.sample_rate as f32;
            out.fill(0.0);
            if self.wait <= 0.0 {
                self.wait = 0.0;
                self.pos = self.region.map_or(0, |r| r.0);
            }
            return;
        }
        let frames_out = out.len() / 2;
        let in_frames = ((frames_out as f32 * self.rate).round() as usize).max(2);
        self.input.clear();
        self.input.resize(in_frames * 2, 0.0);

        let mut written = 0usize;
        while written < in_frames {
            if let Some((a, b)) = self.region
                && (self.pos < a || self.pos >= b)
            {
                // the gap is the rest at the end of the loop, not a wait before the first pass
                if self.gap > 0.0 && self.pos >= b {
                    self.wait = self.gap;
                    break;
                }
                self.pos = a;
            }
            let limit = self.region.map_or(self.frames, |r| r.1);
            let avail = limit.saturating_sub(self.pos).min(in_frames - written);
            if avail == 0 {
                self.playing = false;
                self.ended = true;
                break;
            }
            let src = &self.samples[self.pos * 2..(self.pos + avail) * 2];
            self.input[written * 2..(written + avail) * 2].copy_from_slice(src);
            self.pos += avail;
            written += avail;
            if self.region.is_none() && self.pos >= self.frames {
                self.playing = false;
                self.ended = true;
                break;
            }
        }
        out.fill(0.0);
        self.stretch.process(&self.input, out);
    }
}

pub struct Engine {
    shared: Arc<Shared>,
    tx: mpsc::Sender<Cmd>,
    _stream: cpal::Stream,
}

impl Engine {
    pub fn open(
        samples: Arc<Vec<f32>>,
        sample_rate: u32,
        speed: f32,
        region: Option<(f64, f64)>,
    ) -> Result<Self, String> {
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or("no hay dispositivo de salida")?;
        let configs = device.supported_output_configs().map_err(|e| e.to_string())?;
        let supported = configs
            .into_iter()
            .find(|c| {
                c.channels() == 2
                    && c.sample_format() == SampleFormat::F32
                    && c.min_sample_rate() <= sample_rate
                    && c.max_sample_rate() >= sample_rate
            })
            .ok_or_else(|| format!("la salida no admite estéreo f32 a {sample_rate} Hz"))?;
        let config: StreamConfig = supported.with_sample_rate(sample_rate).into();

        let frames = samples.len() / 2;
        let shared = Arc::new(Shared {
            pos: AtomicU64::new(0),
            playing: AtomicBool::new(false),
            ended: AtomicBool::new(false),
            rate: AtomicU32::new(sample_rate),
        });
        let mut voice = Voice {
            samples,
            frames,
            sample_rate,
            pos: 0,
            rate: speed.clamp(0.25, 2.0),
            playing: false,
            ended: false,
            region: None,
            gap: 0.0,
            wait: 0.0,
            stretch: Stretch::new(2, (sample_rate as f32 * 0.2) as usize, (sample_rate as f32 * 0.03) as usize),
            input: Vec::new(),
        };
        voice.apply(Cmd::Region(region));

        let (tx, rx) = mpsc::channel::<Cmd>();
        let live = shared.clone();
        let stream = device
            .build_output_stream(
                config,
                move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    while let Ok(cmd) = rx.try_recv() {
                        voice.apply(cmd);
                    }
                    voice.render(out);
                    live.pos.store(voice.pos as u64, Ordering::Relaxed);
                    live.playing.store(voice.playing, Ordering::Relaxed);
                    live.ended.store(voice.ended, Ordering::Relaxed);
                },
                |err| eprintln!("audio: {err}"),
                None,
            )
            .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Self { shared, tx, _stream: stream })
    }

    pub fn play(&self, on: bool) {
        // Report the intent before the audio thread drains it: the first frame after the
        // click used to still read "paused", so the UI stopped polling and froze.
        self.shared.playing.store(on, Ordering::Relaxed);
        if on {
            self.shared.ended.store(false, Ordering::Relaxed);
        }
        let _ = self.tx.send(Cmd::Play(on));
    }

    pub fn seek(&self, secs: f64) {
        let _ = self.tx.send(Cmd::Seek(secs));
    }

    pub fn speed(&self, speed: f32) {
        let _ = self.tx.send(Cmd::Speed(speed));
    }

    /// Seconds of silence before the loop starts again.
    pub fn gap(&self, secs: f32) {
        let _ = self.tx.send(Cmd::Gap(secs));
    }

    pub fn region(&self, region: Option<(f64, f64)>) {
        let _ = self.tx.send(Cmd::Region(region));
    }

    pub fn pos_secs(&self) -> f64 {
        let rate = self.shared.rate.load(Ordering::Relaxed).max(1) as f64;
        self.shared.pos.load(Ordering::Relaxed) as f64 / rate
    }

    pub fn playing(&self) -> bool {
        self.shared.playing.load(Ordering::Relaxed)
    }

    pub fn ended(&self) -> bool {
        self.shared.ended.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peaks_track_amplitude() {
        let mut quiet = Vec::new();
        let mut loud = Vec::new();
        for i in 0..1000 {
            let v = if i < 500 { 0.1 } else { 0.9 };
            quiet.push(v * 0.1);
            quiet.push(v * 0.1);
            loud.push(v);
            loud.push(v);
        }
        let pq = peaks(&quiet, 10);
        let pl = peaks(&loud, 10);
        assert_eq!(pq.len(), 10);
        assert!(pl[0] < pl[9], "later buckets are louder: {pl:?}");
        assert!(pq[0] < pq[9] * 0.5, "shape survives normalization: {pq:?}");
        assert!((pl[9] - 1.0).abs() < 1e-5, "the loudest bucket fills the row");
    }

    #[test]
    fn regions_are_seconds_not_speed_multiples() {
        let clip = Clip::synthetic(2.0);
        let mut voice = Voice {
            samples: clip.samples.clone(),
            frames: clip.frames(),
            sample_rate: clip.sample_rate,
            pos: 0,
            rate: 0.5,
            playing: false,
            ended: false,
            region: None,
            gap: 0.0,
            wait: 0.0,
            stretch: Stretch::preset_default(2, clip.sample_rate),
            input: Vec::new(),
        };
        voice.apply(Cmd::Region(Some((0.5, 1.0))));
        let (a, b) = voice.region.unwrap();
        assert_eq!(a, 22_050, "half a second of 44.1 kHz");
        assert_eq!(b, 44_100);
        voice.apply(Cmd::Seek(1.5));
        assert_eq!(voice.pos, 66_150, "seek ignores the playback speed");
    }

    #[test]
    fn the_voice_loops_a_region_at_double_speed() {
        let clip = Clip::synthetic(2.0);
        let mut voice = Voice {
            samples: clip.samples.clone(),
            frames: clip.frames(),
            sample_rate: clip.sample_rate,
            pos: 0,
            rate: 1.0,
            playing: false,
            ended: false,
            region: None,
            gap: 0.0,
            wait: 0.0,
            stretch: Stretch::preset_default(2, clip.sample_rate),
            input: Vec::new(),
        };
        voice.apply(Cmd::Region(Some((0.5, 1.0))));
        voice.apply(Cmd::Speed(2.0));
        voice.apply(Cmd::Play(true));

        let mut out = vec![0.0f32; 1024 * 2];
        let mut energy = 0.0f32;
        let mut outside = 0usize;
        // two seconds of output at 2x eats four seconds of a half-second loop
        for _ in 0..86 {
            voice.render(&mut out);
            energy += out.iter().map(|v| v * v).sum::<f32>();
            let at = voice.pos as f64 / voice.sample_rate as f64;
            if !(0.5 - 1e-3..=1.0 + 1e-3).contains(&at) {
                outside += 1;
            }
        }
        assert!(energy > 1.0, "the loop is audible: {energy}");
        assert_eq!(outside, 0, "playback never leaves A-B");
        assert!(voice.playing && !voice.ended, "a loop does not end");
    }

    #[test]
    fn the_loop_rests_for_the_gap_before_starting_again() {
        let clip = Clip::synthetic(2.0);
        let mut voice = Voice {
            samples: clip.samples.clone(),
            frames: clip.frames(),
            sample_rate: clip.sample_rate,
            pos: 0,
            rate: 1.0,
            playing: false,
            ended: false,
            region: None,
            gap: 0.0,
            wait: 0.0,
            stretch: Stretch::preset_default(2, clip.sample_rate),
            input: Vec::new(),
        };
        voice.apply(Cmd::Gap(0.5));
        voice.apply(Cmd::Region(Some((0.5, 1.0))));
        voice.apply(Cmd::Play(true));

        let mut out = vec![0.0f32; 1024 * 2];
        let block: f64 = 1024.0 / 44_100.0;
        let (mut run, mut silent, mut loud_after) = (0usize, 0usize, false);
        for _ in 0..((0.5 / block) as usize + 60) {
            voice.render(&mut out);
            let energy: f32 = out.iter().map(|v| v * v).sum();
            if energy < 1e-6 {
                run += 1;
                silent = silent.max(run);
            } else {
                if run > 0 {
                    loud_after = true;
                }
                run = 0;
            }
        }
        let expected = (0.5 / block).round() as i64;
        assert!(
            (silent as i64 - expected).abs() <= 2,
            "half a second of silence: {silent} blocks, expected {expected}"
        );
        assert!(loud_after, "the loop starts again after the gap");
        assert!(voice.playing && !voice.ended);
    }

    #[test]
    fn the_engine_reports_playing_the_moment_it_is_asked() {
        let clip = Clip::synthetic(0.2);
        let Ok(engine) = Engine::open(clip.samples.clone(), clip.sample_rate, 1.0, None) else {
            return; // no output device in this session
        };
        engine.play(true);
        assert!(engine.playing(), "an asked-for playback shows in the UI at once");
        engine.play(false);
        assert!(!engine.playing());
    }

    #[test]
    fn speed_keeps_the_pitch() {
        use std::f32::consts::TAU;
        let rate = 44_100u32;
        let frames = rate as usize * 2;
        let mut samples = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let v = (i as f32 / rate as f32 * 440.0 * TAU).sin() * 0.5;
            samples.push(v);
            samples.push(v);
        }
        for speed in [0.5f32, 1.0, 2.0] {
            let mut voice = Voice {
                samples: Arc::new(samples.clone()),
                frames,
                sample_rate: rate,
                pos: 0,
                rate: speed,
                playing: false,
                ended: false,
                region: None,
                gap: 0.0,
                wait: 0.0,
                stretch: Stretch::preset_default(2, rate),
                input: Vec::new(),
            };
            voice.apply(Cmd::Play(true));
            let mut out = vec![0.0f32; 2048 * 2];
            let mut mono: Vec<f32> = Vec::new();
            for _ in 0..20 {
                voice.render(&mut out);
                mono.extend(out.chunks(2).map(|c| (c[0] + c[1]) * 0.5));
            }
            let win = &mono[rate as usize / 4..rate as usize / 4 + rate as usize * 2 / 5];
            let crossings = win.windows(2).filter(|w| (w[0] <= 0.0) != (w[1] <= 0.0)).count();
            let hz = crossings as f32 / 2.0 / (win.len() as f32 / rate as f32);
            assert!((hz - 440.0).abs() < 25.0, "{speed}x plays {hz:.0} Hz, not 440");
        }
    }

    /// Opens and closes the real output device; keeps the stream silent.
    #[test]
    fn the_speakers_accept_the_clip_format() {
        let clip = Clip::synthetic(0.2);
        if let Ok(engine) = Engine::open(clip.samples, clip.sample_rate, 1.0, None) {
            engine.play(false);
        }
    }
}
