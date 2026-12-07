//! A click track on its own output stream, aligned to the song's beat grid.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, StreamConfig};

const CLICK_SECS: f32 = 0.055;

/// One beat's click at `rate`: a decaying sine, higher and louder on the downbeat.
pub fn click(rate: u32, accent: bool) -> Vec<f32> {
    let frames = (rate as f32 * CLICK_SECS) as usize;
    let hz = if accent { 1568.0 } else { 1046.0 };
    let gain = if accent { 0.45 } else { 0.3 };
    (0..frames)
        .map(|i| {
            let t = i as f32 / rate as f32;
            ((t * hz * std::f32::consts::TAU).sin() * (-t * 45.0).exp() * gain) as f32
        })
        .collect()
}

/// Seconds between beats.
pub fn interval(bpm: f32) -> f64 {
    60.0 / bpm.clamp(20.0, 400.0) as f64
}

/// The first beat position at or after `pos`, on a grid anchored at the start of the song.
pub fn next_beat(pos: f64, bpm: f32) -> f64 {
    let step = interval(bpm);
    (pos.max(0.0) / step).ceil() * step
}

struct Shared {
    on: AtomicBool,
    /// BPM × 100.
    bpm: AtomicU32,
    /// Song position the grid aligns to, as f64 bits.
    start: AtomicU64,
    beats: AtomicU32,
}

pub struct Metronome {
    shared: Arc<Shared>,
    _stream: cpal::Stream,
}

impl Metronome {
    pub fn open(bpm: f32, beats: u32) -> Result<Self, String> {
        let shared = Arc::new(Shared {
            on: AtomicBool::new(false),
            bpm: AtomicU32::new((bpm * 100.0) as u32),
            start: AtomicU64::new(0.0f64.to_bits()),
            beats: AtomicU32::new(beats.max(1)),
        });
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or(t!("no hay dispositivo de salida"))?;
        let supported = device.default_output_config().map_err(|e| e.to_string())?;
        if supported.channels() != 2 || supported.sample_format() != SampleFormat::F32 {
            return Err(t!("la tarjeta no ofrece estéreo f32 por defecto").to_string());
        }
        let rate = supported.sample_rate();
        let config: StreamConfig = supported.into();

        let accent_click = click(rate, true);
        let plain_click = click(rate, false);
        let mut sounding: Option<(bool, usize)> = None;
        let mut wait = 0.0f64;
        let mut beat = 0u32;
        let mut started = false;
        let mut start_seen = f64::NAN;
        let sh = shared.clone();
        let stream = device
            .build_output_stream(
                config,
                move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    out.fill(0.0);
                    if !sh.on.load(Ordering::Relaxed) {
                        started = false;
                        sounding = None;
                        return;
                    }
                    let bpm = sh.bpm.load(Ordering::Relaxed) as f32 / 100.0;
                    let beats = sh.beats.load(Ordering::Relaxed).max(1);
                    let pos = f64::from_bits(sh.start.load(Ordering::Relaxed));
                    // a seek or an align() moves the anchor: restart the grid there
                    if !started || pos != start_seen {
                        wait = ((next_beat(pos, bpm) - pos) * rate as f64).max(0.0);
                        beat = ((pos / interval(bpm)).round() as u32) % beats;
                        started = true;
                        start_seen = pos;
                    }
                    let frames = out.len() / 2;
                    for f in 0..frames {
                        if wait <= 0.0 {
                            sounding = Some((beat == 0, 0));
                            beat = (beat + 1) % beats;
                            wait += interval(bpm) * rate as f64;
                        }
                        if let Some((accent, i)) = sounding.as_mut() {
                            let buf = if *accent { &accent_click } else { &plain_click };
                            if let Some(v) = buf.get(*i) {
                                out[f * 2] += v;
                                out[f * 2 + 1] += v;
                                *i += 1;
                            } else {
                                sounding = None;
                            }
                        }
                        wait -= 1.0;
                    }
                },
                |e| eprintln!("metrónomo: {e}"),
                None,
            )
            .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Self {
            shared,
            _stream: stream,
        })
    }

    pub fn play(&self, on: bool) {
        if on {
            self.shared.on.store(true, Ordering::Relaxed);
        } else {
            self.shared.on.store(false, Ordering::Relaxed);
        }
    }

    pub fn bpm(&self, bpm: f32) {
        self.shared
            .bpm
            .store((bpm * 100.0) as u32, Ordering::Relaxed);
    }

    pub fn beats(&self, beats: u32) {
        self.shared.beats.store(beats.max(1), Ordering::Relaxed);
    }

    /// Lines the grid up with the song at `at`; the next click lands on the next beat.
    pub fn align(&self, at: f64) {
        self.shared
            .start
            .store(at.max(0.0).to_bits(), Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_click_is_a_short_loud_burst() {
        let c = click(44_100, false);
        assert!((c.len() as f32 / 44_100.0 - CLICK_SECS).abs() < 1e-3);
        let peak = c.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(peak > 0.2 && peak < 0.6, "{peak}");
        assert!(c.last().unwrap().abs() < 0.01, "it fades out");
        assert!(click(44_100, true).len() == c.len());
    }

    #[test]
    fn beats_follow_the_tempo() {
        assert!((interval(120.0) - 0.5).abs() < 1e-9);
        assert!((interval(60.0) - 1.0).abs() < 1e-9);
        assert!((next_beat(0.0, 120.0) - 0.0).abs() < 1e-9);
        assert!((next_beat(0.2, 120.0) - 0.5).abs() < 1e-9);
        assert!((next_beat(0.5, 120.0) - 0.5).abs() < 1e-9);
    }
}
