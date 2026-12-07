use super::*;

/// Lane name from the file audio-separator wrote: `song (Vocals)_model.flac` → `Vocals`.
pub(crate) fn lane_name(path: &Path) -> String {
    let file = path
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    for (needle, label) in [
        ("vocal", "Vocals"),
        ("drum", "Drums"),
        ("bass", "Bass"),
        ("guitar", "Guitar"),
        ("piano", "Piano"),
        ("other", "Other"),
        ("instrumental", "Instrumental"),
    ] {
        if file.contains(needle) {
            return label.to_string();
        }
    }
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut chars = stem.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => t!("Pista").to_string(),
    }
}

pub(crate) fn lane_rank(name: &str) -> usize {
    match name {
        "Vocals" => 0,
        "Drums" => 1,
        "Bass" => 2,
        "Other" => 3,
        "Guitar" => 4,
        "Piano" => 5,
        "Instrumental" => 6,
        _ => 7,
    }
}

/// One separation run, as handed to its worker thread.
pub(crate) struct SepJob {
    pub(crate) models_dir: PathBuf,
    pub(crate) exe: PathBuf,
    pub(crate) use_dml: bool,
    pub(crate) input: PathBuf,
    pub(crate) out: PathBuf,
    pub(crate) model: Model,
    pub(crate) tx: Sender<Msg>,
    pub(crate) cancel: Arc<AtomicBool>,
}

pub(crate) fn separate_worker(job: SepJob) {
    let SepJob {
        models_dir,
        exe,
        use_dml,
        input,
        out,
        model,
        tx,
        cancel,
    } = job;
    let _ = tx.send(Msg::SepStems(
        model
            .stems
            .iter()
            .map(|s| (s.clone(), StemState::Queued))
            .collect(),
    ));
    let _ = tx.send(Msg::Sep(0.0, t!("Preparando el audio.").to_string()));
    let source = match stage_audio(&input) {
        Ok(path) => path,
        Err(e) => {
            let _ = tx.send(Msg::Fail(t!("No se pudo leer el audio: %{e}", e = e).to_string()));
            return;
        }
    };
    let mut cmd = Command::new(&exe);
    cmd.arg(&source)
        .arg("-m")
        .arg(&model.filename)
        .arg("--output_dir")
        .arg(&out)
        .arg("--output_format")
        .arg("FLAC")
        .arg("--model_file_dir")
        .arg(&models_dir);
    if use_dml {
        cmd.arg("--use_directml");
    }
    let names: Vec<String> = model.stems.clone();
    let mut shown = 0usize;
    let r = stream(cmd, &cancel, |line| {
        if let Some(p) = percent(line) {
            let _ = tx.send(Msg::Sep(p.clamp(0.0, 99.0), t!("Procesando…").to_string()));
            let done = ((p / 100.0) * names.len() as f32) as usize;
            if done != shown {
                shown = done;
                let states = names
                    .iter()
                    .enumerate()
                    .map(|(i, n)| {
                        let st = if i + 1 < done {
                            StemState::Done
                        } else if i < done.max(1) {
                            StemState::Working
                        } else {
                            StemState::Queued
                        };
                        (n.clone(), st)
                    })
                    .collect();
                let _ = tx.send(Msg::SepStems(states));
            }
        } else if line.contains("Separation complete") {
            let _ = tx.send(Msg::Sep(99.0, t!("Escribiendo las pistas…").to_string()));
        }
    });
    let _ = std::fs::remove_file(&source);
    if let Err(e) = r {
        let _ = tx.send(Msg::Fail(e));
        return;
    }
    let mut outputs: Vec<PathBuf> = std::fs::read_dir(&out)
        .map(|dir| {
            dir.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    p.extension()
                        .is_some_and(|x| x.eq_ignore_ascii_case("flac"))
                })
                .collect()
        })
        .unwrap_or_default();
    outputs.sort();
    if outputs.is_empty() {
        let _ = tx.send(Msg::Fail(
            t!("La separación terminó sin escribir pistas.").to_string(),
        ));
        return;
    }
    let _ = tx.send(Msg::SepDone(outputs));
}

/// Decode the song ourselves into a plain WAV before separating: the libsndfile
/// builds audio-separator ships choke on some valid MP3s with "Unspecified
/// internal error", and our symphonia decoder already reads them.
pub(crate) fn stage_audio(input: &Path) -> Result<PathBuf, String> {
    let clip = crate::audio::load(input)?;
    if clip.samples.len() * 2 > u32::MAX as usize - 44 {
        return Err(t!("el audio es demasiado largo para un WAV de 32 bits").to_string());
    }
    let dir = std::env::temp_dir().join(format!("stemruner-audio-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().replace(':', "_"))
        .unwrap_or_default();
    let path = dir.join(format!("{stem}.wav"));
    std::fs::write(&path, wav16(clip.sample_rate, &clip.samples)).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Stereo 16-bit PCM WAV, the format libsndfile handles most reliably.
pub(crate) fn wav16(rate: u32, samples: &[f32]) -> Vec<u8> {
    // callers keep the data under 4 GiB (see the guard in stage_audio)
    let data = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}
