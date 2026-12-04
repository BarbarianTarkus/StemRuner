//! Song tempo and meter from the decoded audio: energy flux plus autocorrelation.
//!
//! No model and no dependency: a steady pulse shows up as a peak in the
//! autocorrelation of the onset envelope, and the accents repeating every bar
//! give the meter. When the song has no steady pulse (speech, ambient) this
//! returns `None` and the metronome keeps its BPM.

const HOP: usize = 512;
const MIN_BPM: f32 = 60.0;
const MAX_BPM: f32 = 200.0;

/// Tempo and, when the accents repeat clearly, the meter of `samples`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tempo {
    pub bpm: f32,
    /// Beats per bar, 2 to 7, or `None` when every beat sounds the same.
    pub beats: Option<u32>,
}

/// Tempo and meter of `samples` (stereo interleaved), or `None` without a steady pulse.
pub fn analyze(samples: &[f32], rate: u32) -> Option<Tempo> {
    if rate == 0 || samples.is_empty() {
        return None;
    }
    let fps = rate as f32 / HOP as f32;
    let frames = samples.len() / 2;
    // A minute from the middle: intros and outros often have no steady pulse.
    let window = (60.0 * rate as f32) as usize;
    let (start, len) = if frames > window {
        ((frames - window) / 2, window)
    } else {
        (0, frames)
    };
    let env = envelope(&samples[start * 2..(start + len) * 2]);
    if env.len() < (fps * 4.0) as usize {
        return None;
    }
    // Onset strength: the rises only, with the average level removed.
    let flux: Vec<f32> = env.windows(2).map(|w| (w[1] - w[0]).max(0.0)).collect();
    let mean = flux.iter().sum::<f32>() / flux.len() as f32;
    let x: Vec<f32> = flux.iter().map(|v| v - mean).collect();
    let energy: f32 = x.iter().map(|v| v * v).sum();
    if energy <= 1e-9 {
        return None;
    }
    let n = x.len();
    let min = (fps * 60.0 / MAX_BPM).floor().max(2.0) as usize;
    let max = (fps * 60.0 / MIN_BPM).ceil() as usize;
    if max + 2 >= n {
        return None;
    }
    let corr: Vec<f32> = (0..=max)
        .map(|lag| {
            let sum: f32 = (0..n - lag).map(|i| x[i] * x[i + lag]).sum();
            sum / energy
        })
        .collect();
    // The log-normal prior prefers 120: songs often pulse twice per bar, and the
    // double-time reading of a 90 BPM groove is 180, which is rare.
    let (mut best_lag, mut best_score) = (0usize, f32::MIN);
    for lag in min..=max {
        let bpm = 60.0 * fps / lag as f32;
        let octaves = (bpm / 120.0).log2();
        let prior = (-0.5 * (octaves / 0.7).powi(2)).exp();
        let score = corr[lag] * prior;
        if score > best_score {
            best_lag = lag;
            best_score = score;
        }
    }
    if best_score < 0.08 {
        return None;
    }
    // Parabolic interpolation around the peak for a period between whole frames.
    let (a, b, c) = (corr[best_lag - 1], corr[best_lag], corr[best_lag + 1]);
    let denom = a - 2.0 * b + c;
    let shift = if denom.abs() > 1e-9 {
        (0.5 * (a - c) / denom).clamp(-0.5, 0.5)
    } else {
        0.0
    };
    let lag = best_lag as f32 + shift;
    let bpm = 60.0 * fps / lag.max(1.0);
    Some(Tempo {
        bpm: ((bpm * 10.0).round() / 10.0).clamp(40.0, 240.0),
        beats: meter(&flux, lag.max(1.0)),
    })
}

/// Beats per bar from the accent pattern: the beat-synchronous onsets repeat
/// every bar, so the autocorrelation at N beats peaks at the true N.
fn meter(flux: &[f32], period: f32) -> Option<u32> {
    if flux.is_empty() || period < 2.0 {
        return None;
    }
    // Beat grid with the most onset energy: the phase of the pulse. A short
    // window around each beat keeps the next attack out of the previous bin.
    let half = (0.2 * period).max(0.5);
    let mut phase = 0.0;
    let mut best_sum = f32::MIN;
    for start in 0..period.ceil() as usize {
        let mut sum = 0.0;
        let mut at = start as f32;
        while at + half < flux.len() as f32 {
            sum += beat_strength(flux, at, half);
            at += period;
        }
        if sum > best_sum {
            best_sum = sum;
            phase = start as f32;
        }
    }
    let mut beats = Vec::new();
    let mut at = phase;
    while at + half < flux.len() as f32 {
        beats.push(beat_strength(flux, at, half));
        at += period;
    }
    if beats.len() < 10 {
        return None;
    }
    let mean = beats.iter().sum::<f32>() / beats.len() as f32;
    let (lo, hi) = beats
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    // Equal beats carry no accent pattern; tiny ripples must not fake one.
    if hi - lo < 0.15 * mean {
        return None;
    }
    let y: Vec<f32> = beats.iter().map(|v| v - mean).collect();
    let mut best_score = 0.0;
    let mut best_beats = 0;
    for n in 2..=7usize {
        // Four bars of the same accent; fewer is not enough to trust it.
        if y.len() < 4 * n + 2 {
            continue;
        }
        let m = y.len() - n;
        let (mut num, mut ea, mut eb) = (0.0, 0.0, 0.0);
        for i in 0..m {
            num += y[i] * y[i + n];
            ea += y[i] * y[i];
            eb += y[i + n] * y[i + n];
        }
        let denom = (ea * eb).sqrt();
        if denom <= 1e-9 {
            continue;
        }
        let score = (num / denom) * prior(n as u32);
        if score > best_score {
            best_score = score;
            best_beats = n as u32;
        }
    }
    (best_score > 0.12).then_some(best_beats)
}

/// A bar of four is the norm, so a weak pattern does not beat the common reading.
/// The gaps stay small on purpose: a strong 5/4 must still outrank a weak 4/4.
fn prior(beats: u32) -> f32 {
    match beats {
        4 => 1.0,
        3 => 0.95,
        2 => 0.9,
        6 => 0.9,
        5 => 0.85,
        _ => 0.8,
    }
}

/// Onset energy around a beat: a single frame is too sensitive to where the grid
/// falls inside the attack, and a few taps miss sparse spikes.
fn beat_strength(flux: &[f32], at: f32, half: f32) -> f32 {
    let step = 0.5;
    let start = (at - half).max(0.0);
    let end = (at + half).min(flux.len() as f32 - 1.0);
    let mut sum = 0.0;
    let mut pos = start;
    while pos <= end {
        sum += interp(flux, pos);
        pos += step;
    }
    sum * step
}

/// Linear interpolation at a fractional frame position.
fn interp(x: &[f32], pos: f32) -> f32 {
    let i = pos.floor() as usize;
    let f = pos - i as f32;
    match (x.get(i), x.get(i + 1)) {
        (Some(a), Some(b)) => a + (b - a) * f,
        (Some(a), None) => *a,
        _ => 0.0,
    }
}

/// RMS level per analysis hop, with the two channels averaged.
fn envelope(samples: &[f32]) -> Vec<f32> {
    samples
        .chunks_exact(HOP * 2)
        .map(|c| {
            let energy: f32 = c
                .chunks_exact(2)
                .map(|f| {
                    let mono = 0.5 * (f[0] + f[1]);
                    mono * mono
                })
                .sum();
            (energy / HOP as f32).sqrt()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::analyze;

    /// Decaying 1 kHz burst every beat, so the onset envelope has sharp peaks.
    fn clicks(bpm: f32, secs: f32, rate: u32) -> Vec<f32> {
        bursts(bpm, 1, secs, rate)
    }

    /// The same burst, louder on the first beat of every `beats` bar.
    fn accented(bpm: f32, beats: u32, secs: f32, rate: u32) -> Vec<f32> {
        bursts(bpm, beats, secs, rate)
    }

    fn bursts(bpm: f32, beats: u32, secs: f32, rate: u32) -> Vec<f32> {
        let frames = (rate as f32 * secs) as usize;
        let mut out = vec![0.0f32; frames * 2];
        let period = (rate as f32 * 60.0 / bpm) as usize;
        // Long enough that at least one analysis hop is fully inside it: a
        // burst shorter than the hop would alternate its RMS with the alignment.
        let burst = (rate as f32 * 0.06) as usize;
        let mut at = (rate as f32 * 0.1) as usize;
        let mut beat = 0u32;
        while at + burst < frames {
            let gain = if beat % beats.max(1) == 0 { 1.0 } else { 0.35 };
            for i in 0..burst {
                let t = i as f32 / rate as f32;
                // Flat amplitude: a decay makes the RMS depend on where the hop falls.
                let v = (t * 1000.0 * std::f32::consts::TAU).sin() * gain;
                out[(at + i) * 2] = v;
                out[(at + i) * 2 + 1] = v;
            }
            at += period;
            beat += 1;
        }
        out
    }

    #[test]
    fn finds_the_pulse_of_a_click_track() {
        let rate = 22_050;
        for expected in [100.0, 150.0] {
            let found = analyze(&clicks(expected, 20.0, rate), rate)
                .expect("a steady click has a tempo")
                .bpm;
            assert!(
                (found - expected).abs() < 2.0,
                "expected {expected}, got {found}"
            );
        }
    }

    #[test]
    fn finds_the_meter_of_accented_bars() {
        let rate = 22_050;
        for (bpm, beats) in [(100.0, 3u32), (120.0, 4), (100.0, 5), (120.0, 6)] {
            let found = analyze(&accented(bpm, beats, 30.0, rate), rate)
                .unwrap_or_else(|| panic!("a click track at {bpm} with an accent every {beats}"));
            assert!(
                (found.bpm - bpm).abs() < 2.0,
                "expected {bpm}, got {}",
                found.bpm
            );
            assert_eq!(found.beats, Some(beats), "at {bpm} BPM");
        }
    }

    #[test]
    fn a_flat_pulse_has_a_tempo_but_no_meter() {
        let rate = 22_050;
        let found = analyze(&clicks(120.0, 20.0, rate), rate).expect("a steady click has a tempo");
        assert!((found.bpm - 120.0).abs() < 2.0);
        assert_eq!(
            found.beats, None,
            "every beat sounds the same: no bar to infer"
        );
    }

    #[test]
    fn silence_and_noise_have_no_tempo() {
        let rate = 22_050;
        assert!(analyze(&vec![0.0; rate as usize * 12], rate).is_none());
        let mut seed = 7u32;
        let noise: Vec<f32> = (0..rate as usize * 12)
            .flat_map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let v = (seed >> 8) as f32 / (1 << 24) as f32 - 0.5;
                [v, v]
            })
            .collect();
        assert!(analyze(&noise, rate).is_none());
    }
}
