//! Song tempo from the decoded audio: energy flux plus autocorrelation.
//!
//! No model and no dependency: a steady pulse shows up as a peak in the
//! autocorrelation of the onset envelope. When the song has no steady pulse
//! (speech, ambient) this returns `None` and the metronome keeps its BPM.

const HOP: usize = 512;
const MIN_BPM: f32 = 60.0;
const MAX_BPM: f32 = 200.0;

/// Beats per minute of `samples` (stereo interleaved), or `None` without a steady pulse.
pub fn bpm(samples: &[f32], rate: u32) -> Option<f32> {
    if rate == 0 || samples.is_empty() {
        return None;
    }
    let fps = rate as f32 / HOP as f32;
    let frames = samples.len() / 2;
    // A minute from the middle: intros and outros often have no steady pulse.
    let window = (60.0 * rate as f32) as usize;
    let (start, len) = if frames > window { ((frames - window) / 2, window) } else { (0, frames) };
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
    let shift = if denom.abs() > 1e-9 { (0.5 * (a - c) / denom).clamp(-0.5, 0.5) } else { 0.0 };
    let lag = best_lag as f32 + shift;
    let bpm = 60.0 * fps / lag.max(1.0);
    Some(((bpm * 10.0).round() / 10.0).clamp(40.0, 240.0))
}

/// RMS level per analysis hop, with the two channels averaged.
fn envelope(samples: &[f32]) -> Vec<f32> {
    samples
        .chunks_exact(HOP * 2)
        .map(|c| {
            let energy: f32 = c.chunks_exact(2).map(|f| {
                let mono = 0.5 * (f[0] + f[1]);
                mono * mono
            }).sum();
            (energy / HOP as f32).sqrt()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::bpm;

    /// Decaying 1 kHz burst every beat, so the onset envelope has sharp peaks.
    fn clicks(bpm: f32, secs: f32, rate: u32) -> Vec<f32> {
        let frames = (rate as f32 * secs) as usize;
        let mut out = vec![0.0f32; frames * 2];
        let period = (rate as f32 * 60.0 / bpm) as usize;
        let burst = (rate as f32 * 0.03) as usize;
        let mut at = (rate as f32 * 0.1) as usize;
        while at + burst < frames {
            for i in 0..burst {
                let t = i as f32 / rate as f32;
                let v = (t * 1000.0 * std::f32::consts::TAU).sin() * (-t * 60.0).exp();
                out[(at + i) * 2] = v;
                out[(at + i) * 2 + 1] = v;
            }
            at += period;
        }
        out
    }

    #[test]
    fn finds_the_pulse_of_a_click_track() {
        let rate = 22_050;
        for expected in [100.0, 150.0] {
            let found = bpm(&clicks(expected, 20.0, rate), rate).expect("a steady click has a tempo");
            assert!((found - expected).abs() < 2.0, "expected {expected}, got {found}");
        }
    }

    #[test]
    fn silence_and_noise_have_no_tempo() {
        let rate = 22_050;
        assert!(bpm(&vec![0.0; rate as usize * 12], rate).is_none());
        let mut seed = 7u32;
        let noise: Vec<f32> = (0..rate as usize * 12)
            .flat_map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let v = (seed >> 8) as f32 / (1 << 24) as f32 - 0.5;
                [v, v]
            })
            .collect();
        assert!(bpm(&noise, rate).is_none());
    }
}
