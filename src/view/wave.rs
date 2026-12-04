//! Drawing a waveform: cached extremes per pixel column, the view modes and the overlays.

use super::*;
use crate::audio::{self, Col};
use crate::settings::WaveMode;

/// What a waveform is drawn from: fragment bands, the cached extremes and how to read them.
pub(crate) struct WaveArgs {
    pub(crate) bands: Vec<(f64, f64, Color)>,
    pub(crate) wave: Arc<audio::Wave>,
    pub(crate) samples: Arc<Vec<f32>>,
    pub(crate) frames: usize,
    pub(crate) rate: f64,
    pub(crate) channels: usize,
    pub(crate) pick: Option<usize>,
    pub(crate) tint: Color,
}

/// The wave itself, at any height: fragment bands, peaks, the A-B band and the playhead.
pub(crate) fn wave_shape(
    s: &State,
    p: &Pal,
    args: WaveArgs,
) -> impl Fn([f32; 2], f32) -> Shape + 'static {
    let WaveArgs {
        bands,
        wave,
        samples,
        frames,
        rate,
        channels,
        pick,
        tint,
    } = args;
    let (start, span) = s.view_range();
    let (a, b) = (s.a, s.b);
    let head = s.playhead;
    let mode = s.wave_mode;
    let accent = p.accent;
    let span_min = span.max(1e-9);
    move |size: [f32; 2], _scale: f32| {
        let (w, h) = (size[0], size[1]);
        let mut shape = Shape::new();
        if w <= 0.0 || h <= 0.0 || span <= 0.0 {
            return shape;
        }
        let x_of = |t: f64| (((t - start) / span_min) as f32 * w).clamp(0.0, w);
        let mid = h * 0.5;
        shape = shape.line([0.0, mid], [w, mid], 0.5, LineCap::Butt, tint.alpha(0.3));

        for (fa, fb, color) in &bands {
            let (x0, x1) = (x_of(*fa), x_of(*fb));
            if x1 - x0 < 1.0 {
                continue;
            }
            shape = shape.fill(
                vec![[x0, 0.0], [x1, 0.0], [x1, h], [x0, h]],
                color.alpha(0.18),
            );
            shape = shape.line([x0, 0.0], [x0, h], 1.5, LineCap::Butt, color.alpha(0.45));
            shape = shape.rounded_rect([x0, h - 3.0, x1 - x0, 3.0], 1.5, color.alpha(0.9));
        }

        // every sample counts: exact reads when zoomed in, the cached extremes when zoomed out
        if frames > 0 && !wave.is_empty() {
            let f0 = (start.max(0.0) * rate).min(frames as f64);
            let f1 = ((start + span).max(0.0) * rate).min(frames as f64);
            let cols = w.round().max(1.0) as usize;
            let cols = columns(&wave, &samples, channels, pick, frames, f0, f1, cols);
            shape = body(shape, &cols, mode, mid, wave.peak, tint);
        }

        // A-B: a visible band, two solid edges, and a handle at each end
        if let (Some(a), Some(b)) = (a, b) {
            let (x0, x1) = (x_of(a), x_of(b));
            if x1 > x0 {
                shape = shape.fill(
                    vec![[x0, 0.0], [x1, 0.0], [x1, h], [x0, h]],
                    accent.alpha(0.30),
                );
                shape = shape.rounded_rect([x0 - 3.0, 0.0, 6.0, 16.0], 3.0, accent);
                shape = shape.rounded_rect([x1 - 3.0, h - 16.0, 6.0, 16.0], 3.0, accent);
                shape = shape.line([x0, 0.0], [x0, h], 2.0, LineCap::Butt, accent);
                shape = shape.line([x1, 0.0], [x1, h], 2.0, LineCap::Butt, accent);
            }
        }
        let x = x_of(head);
        shape = shape.rounded_rect([x - 4.0, 0.0, 8.0, 8.0], 4.0, Color::WHITE);
        shape.line([x, 0.0], [x, h], 2.0, LineCap::Butt, Color::WHITE)
    }
}

/// The frames `f0..f1` split into `cols` columns, each read exactly or folded from the table.
pub(crate) fn columns(
    wave: &audio::Wave,
    samples: &[f32],
    channels: usize,
    pick: Option<usize>,
    frames: usize,
    f0: f64,
    f1: f64,
    cols: usize,
) -> Vec<Col> {
    let mut out = Vec::with_capacity(cols);
    if frames == 0 || cols == 0 {
        return out;
    }
    let step = ((f1 - f0).max(1.0)) / cols as f64;
    for i in 0..cols {
        let a = f0 + step * i as f64;
        let b = a + step;
        out.push(if b - a <= audio::BUCKET as f64 {
            let i0 = (a.max(0.0) as usize).min(frames - 1);
            let i1 = ((b.max(0.0) as usize).max(i0 + 1)).min(frames);
            audio::Wave::scan(samples, channels, pick, i0, i1)
        } else {
            wave.fold(a.max(0.0) as usize, b.max(0.0) as usize)
        });
    }
    out
}

/// The body in the current mode, scaled so the loudest sample fills the lane.
fn body(mut shape: Shape, cols: &[Col], mode: WaveMode, mid: f32, peak: f32, tint: Color) -> Shape {
    let scale = (mid - 2.0).max(0.5);
    let k = if peak > 1e-6 { 1.0 / peak } else { 0.0 };
    let amp = |v: f32| (v * k).clamp(0.0, 1.0) * scale;
    for (i, col) in cols.iter().enumerate() {
        let x = i as f32;
        match mode {
            WaveMode::Peaks => {
                let half = amp(col.min.abs().max(col.max.abs())).max(0.5);
                shape = shape.rect([x, mid - half, 1.0, half * 2.0], tint);
            }
            WaveMode::Rms => {
                let halo = amp(col.min.abs().max(col.max.abs())).max(0.5);
                let core = amp(col.rms);
                shape = shape.rect([x, mid - halo, 1.0, halo * 2.0], tint.alpha(0.30));
                shape = shape.rect([x, mid - core, 1.0, core * 2.0], tint);
            }
            WaveMode::Detail => {
                let top = mid - (col.max * k).clamp(-1.0, 1.0) * scale;
                let bottom = mid - (col.min * k).clamp(-1.0, 1.0) * scale;
                let (top, bottom) = (top.min(bottom), top.max(bottom));
                let bottom = bottom.max(top + 0.5);
                shape = shape.rect([x, top, 1.0, bottom - top], tint);
            }
        }
    }
    shape
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spike_survives_a_full_song_view() {
        let mut samples = vec![0.0f32; 100_000];
        samples[37_123] = 0.9;
        let wave = audio::Wave::of(&samples, 1, None);
        let cols = columns(&wave, &samples, 1, None, samples.len(), 0.0, 100_000.0, 400);
        let loudest = cols
            .iter()
            .fold(0.0f32, |m, c| m.max(c.min.abs().max(c.max.abs())));
        assert_eq!(loudest, 0.9, "the fold never loses a transient");
    }

    #[test]
    fn zoomed_in_columns_read_the_exact_samples() {
        let mut samples = vec![0.0f32; 4_000];
        samples[1_500] = -0.8;
        let wave = audio::Wave::of(&samples, 1, None);
        // 1 000 frames over 100 columns: ten samples each, read exact
        let cols = columns(
            &wave,
            &samples,
            1,
            None,
            samples.len(),
            1_000.0,
            2_000.0,
            100,
        );
        assert_eq!(cols[50].min, -0.8);
        assert_eq!(cols[50].max, 0.0);
        assert_eq!(cols[49].min, 0.0);
        assert!(cols.iter().all(|c| c.rms >= 0.0));
    }

    #[test]
    fn a_steady_signal_has_the_same_column_everywhere() {
        let samples = vec![0.25f32; 6_000];
        let wave = audio::Wave::of(&samples, 1, None);
        let cols = columns(&wave, &samples, 1, None, samples.len(), 0.0, 6_000.0, 300);
        assert!(cols.iter().all(|c| *c
            == Col {
                min: 0.25,
                max: 0.25,
                rms: 0.25
            }));
    }
}
