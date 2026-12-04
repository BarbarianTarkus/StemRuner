use super::*;

pub(crate) fn fallback() -> Vec<Model> {
    CURATED
        .iter()
        .map(|(filename, stems)| Model {
            filename: (*filename).into(),
            name: family_name(filename).into(),
            arch: family_arch(filename).into(),
            stems: stems.iter().map(|s| (*s).into()).collect(),
        })
        .collect()
}

/// Parse `list_supported_model_files()`: arch -> friendly name -> {filename, stems, ...}.
pub fn parse_catalog(raw: &str) -> Vec<Model> {
    #[derive(Deserialize)]
    struct Info {
        #[serde(default)]
        filename: Option<String>,
        #[serde(default)]
        stems: Vec<String>,
        #[serde(default)]
        target_stem: Option<String>,
    }
    let start = raw.find('{').unwrap_or(0);
    let Ok(groups) =
        serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&raw[start..])
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (arch, group) in groups {
        let Ok(infos) = serde_json::from_value::<std::collections::BTreeMap<String, Info>>(group)
        else {
            continue;
        };
        for (friendly, info) in infos {
            let Some(filename) = info.filename.filter(|f| safe_filename(f)) else {
                continue;
            };
            let mut stems = info.stems;
            stems.retain(|s| !s.trim().is_empty());
            // Two-stem models report only the target stem; the other side is instrumental.
            if stems.len() == 1 {
                if let Some(target) = &info.target_stem {
                    if !stems.iter().any(|s| s.eq_ignore_ascii_case(target)) {
                        stems.push(target.clone());
                    }
                }
            }
            if stems.is_empty() {
                stems = infer_stems(&filename).iter().map(|s| (*s).into()).collect();
            }
            let name = friendly.split(": ").last().unwrap_or(&friendly).to_string();
            out.push(Model {
                filename,
                name,
                arch: arch.clone(),
                stems,
            });
        }
    }
    out
}

/// Catalog entries are plain file names: anything that could leave the models dir is dropped.
pub(crate) fn safe_filename(name: &str) -> bool {
    std::path::Path::new(name)
        .file_name()
        .and_then(|f| f.to_str())
        == Some(name)
}

pub(crate) fn infer_stems(filename: &str) -> &'static [&'static str] {
    let f = filename.to_ascii_lowercase();
    if f.contains("htdemucs_6s") {
        &["Vocals", "Drums", "Bass", "Guitar", "Piano", "Other"]
    } else if f.contains("htdemucs") {
        &["Vocals", "Drums", "Bass", "Other"]
    } else {
        &["Vocals", "Instrumental"]
    }
}

pub(crate) fn curate(all: Vec<Model>) -> Vec<Model> {
    if all.is_empty() {
        return fallback();
    }
    let mut out = Vec::new();
    for (filename, stems) in CURATED {
        let prefix = filename
            .trim_end_matches(".onnx")
            .trim_end_matches(".ckpt")
            .trim_end_matches(".yaml");
        let found = all.iter().find(|m| {
            m.filename == filename
                || m.filename
                    .trim_end_matches(".onnx")
                    .trim_end_matches(".ckpt")
                    .trim_end_matches(".yaml")
                    == prefix
        });
        match found {
            Some(m) => out.push(m.clone()),
            None => out.push(Model {
                filename: filename.into(),
                name: family_name(filename).into(),
                arch: family_arch(filename).into(),
                stems: stems.iter().map(|s| (*s).into()).collect(),
            }),
        }
    }
    out
}

pub(crate) fn family_arch(filename: &str) -> &'static str {
    let f = filename.to_ascii_lowercase();
    if f.contains("htdemucs") {
        "Demucs"
    } else if f.contains("roformer") {
        "MDXC"
    } else if f.contains("mdx23c") {
        "MDXC"
    } else if f.contains("mdx") {
        "MDX"
    } else {
        "VR"
    }
}

/// DirectML accelerates MDX (ONNX) and VR (PTH); Demucs needs a fused LSTM and
/// RoFormer exhausts torch-directml's allocator, so both stay on CPU.
#[cfg(test)]
pub(crate) fn gpu_supported(filename: &str) -> bool {
    matches!(family_arch(filename), "MDX" | "VR")
}

pub(crate) fn family_name(filename: &str) -> &'static str {
    let f = filename.to_ascii_lowercase();
    if f.contains("htdemucs_6s") {
        "htdemucs_6s"
    } else if f.contains("htdemucs") {
        "htdemucs_ft"
    } else if f.contains("roformer") {
        "BS-Roformer"
    } else if f.contains("mdx23c") {
        "MDX23C"
    } else if f.contains("mdx") {
        "UVR-MDX-NET"
    } else {
        "Modelo"
    }
}

/// (VRAM GB, RAM GB, load label) for the family.
pub fn estimate(filename: &str) -> (f32, f32, &'static str) {
    let f = filename.to_ascii_lowercase();
    if f.contains("htdemucs_6s") {
        (3.2, 4.8, "Compatible")
    } else if f.contains("htdemucs") {
        (2.1, 3.4, "Óptimo")
    } else if f.contains("roformer") || f.contains("mdx23c") {
        (7.4, 9.2, "Ajustado")
    } else if f.contains("mdx") || f.contains("vr") {
        (1.6, 2.5, "Ligero")
    } else {
        (2.0, 3.2, "Compatible")
    }
}
