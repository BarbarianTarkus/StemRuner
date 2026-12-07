//! Phase 2: the portable Python environment and audio-separator, and running one
//! separation. Everything is downloaded on demand into a folder the user picks.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use rune::Tx;
use serde::{Deserialize, Serialize};

/// python-build-standalone: a relocatable CPython with venv and pip (the python.org
/// embeddable build has neither).
const PYTHON_URL: &str = "https://github.com/astral-sh/python-build-standalone/releases/download/20261201/cpython-3.11.18%2B20261201-x86_64-pc-windows-msvc-install_only.tar.gz";
const PYTHON_VERSION: &str = "3.11";
/// Rough size of the environment: Python, PyTorch and the separator.
pub const NEEDED_GB: f32 = 3.5;

/// The models the picker offers, in the designs' order.
const CURATED: [(&str, &[&str]); 6] = [
    ("htdemucs_ft.yaml", &["Vocals", "Drums", "Bass", "Other"]),
    (
        "htdemucs_6s.yaml",
        &["Vocals", "Drums", "Bass", "Guitar", "Piano", "Other"],
    ),
    ("UVR-MDX-NET-Inst_HQ_3.onnx", &["Vocals", "Instrumental"]),
    (
        "model_bs_roformer_ep_317_sdr_12.9755.ckpt",
        &["Vocals", "Instrumental"],
    ),
    ("UVR-MDX-NET-Voc_FT.onnx", &["Vocals", "Instrumental"]),
    ("MDX23C-8KFFT-InstVoc_HQ.ckpt", &["Vocals", "Instrumental"]),
];

#[derive(Clone, Default)]
pub struct Hardware {
    pub ram_gb: f32,
    pub vram_gb: f32,
    pub gpu: String,
    pub free_gb: f32,
}

impl Hardware {
    pub fn ram_label(&self) -> String {
        if self.ram_gb > 0.0 {
            format!("{:.0} GB RAM", self.ram_gb)
        } else {
            t!("RAM desconocida").to_string()
        }
    }

    pub fn gpu_label(&self) -> String {
        if self.vram_gb > 0.0 {
            format!("{:.0} GB VRAM", self.vram_gb)
        } else {
            t!("sin GPU detectada").to_string()
        }
    }

    pub fn accel_label(&self) -> String {
        let gpu = if self.gpu.is_empty() {
            "GPU"
        } else {
            self.gpu.as_str()
        };
        if self.vram_gb >= 2.0 {
            format!("{gpu} · DirectML")
        } else {
            "CPU".into()
        }
    }
}

/// One row of the separation picker, from `audio-separator -l --list_format json`.
#[derive(Clone, Serialize, Deserialize)]
pub struct Model {
    pub filename: String,
    pub name: String,
    pub arch: String,
    pub stems: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum StemFilter {
    #[default]
    All,
    Four,
    Six,
    Two,
}

impl StemFilter {
    pub const ALL: [Self; 4] = [Self::All, Self::Four, Self::Six, Self::Two];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Todos",
            Self::Four => "4 Stems",
            Self::Six => "6 Stems",
            Self::Two => "2 Stems",
        }
    }

    pub fn count(self) -> Option<usize> {
        match self {
            Self::All => None,
            Self::Four => Some(4),
            Self::Six => Some(6),
            Self::Two => Some(2),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StemState {
    Queued,
    Working,
    Done,
}

pub struct Stems {
    pub base: PathBuf,
    /// Where the model weights live; separate from base when the user reuses
    /// a folder they already downloaded models into.
    pub models_dir: PathBuf,
    pub hw: Hardware,
    pub show_install: bool,
    pub show_separate: bool,
    pub env: Option<EnvInfo>,
    /// A venv the user picked instead of the one the installer builds.
    pub external: Option<PathBuf>,
    pub device: String,
    pub probing: bool,
    pub models: Vec<Model>,
    /// 0..=4: the install steps finished or in progress.
    pub step: usize,
    pub pct: f32,
    pub note: String,
    pub error: Option<String>,
    pub busy: bool,
    rx: Option<Receiver<Msg>>,
    cancel: Arc<AtomicBool>,
    pub filter: StemFilter,
    pub selected: Option<String>,
    pub sep_pct: f32,
    pub sep_note: String,
    pub sep_stems: Vec<(String, StemState)>,
    pub separating: bool,
    pub outputs: Vec<PathBuf>,
    /// How long each past separation took: what the estimate is built from.
    pub history: Vec<SepRecord>,
    pub sep_est: Option<f64>,
    sep_started: Option<Instant>,
    sep_audio: f64,
    sep_model: String,
    sep_device: String,
    /// Last live sample of CPU/GPU/RAM/VRAM, while the picker samples.
    pub usage: Option<Usage>,
    usage_rx: Option<Receiver<Usage>>,
    usage_stop: Option<Arc<AtomicBool>>,
}

/// One finished separation: enough to know how many wall seconds each audio
/// second took with this model on this device.
#[derive(Clone, Serialize, Deserialize)]
pub struct SepRecord {
    pub model: String,
    pub device: String,
    pub audio_secs: f64,
    pub wall_secs: f64,
    pub at: u64,
}

pub struct Estimate {
    pub secs: f64,
    pub runs: usize,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct EnvInfo {
    pub variant: String,
    pub created: u64,
}

pub(crate) enum Msg {
    Progress(usize, f32, String),
    Installed(EnvInfo),
    Probed(String, String),
    Catalog(Vec<Model>),
    Sep(f32, String),
    SepStems(Vec<(String, StemState)>),
    SepDone(Vec<PathBuf>),
    Fail(String),
}

impl Default for Stems {
    fn default() -> Self {
        let base = default_base();
        let mut s = Self {
            models_dir: base.join("models"),
            base,
            hw: Hardware::default(),
            show_install: false,
            show_separate: false,
            env: None,
            external: None,
            device: String::new(),
            probing: false,
            models: Vec::new(),
            step: 0,
            pct: 0.0,
            note: String::new(),
            error: None,
            busy: false,
            rx: None,
            cancel: Arc::new(AtomicBool::new(false)),
            filter: StemFilter::All,
            selected: None,
            sep_pct: 0.0,
            sep_note: String::new(),
            sep_stems: Vec::new(),
            separating: false,
            outputs: Vec::new(),
            history: Vec::new(),
            sep_est: None,
            sep_started: None,
            sep_audio: 0.0,
            sep_model: String::new(),
            sep_device: String::new(),
            usage: None,
            usage_rx: None,
            usage_stop: None,
        };
        s.refresh();
        s
    }
}

pub fn default_base() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("StemRuner")
}
mod actions;
mod catalog;
mod hardware;
mod history;
mod install;
mod models;
mod separate;
mod setup;
mod usage;

pub(crate) use catalog::*;
pub(crate) use usage::Usage;
pub(crate) use hardware::*;
pub(crate) use install::*;
pub(crate) use separate::*;

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
      "Demucs": {
        "Demucs v4: htdemucs_ft": {
          "filename": "htdemucs_ft.yaml",
          "stems": ["drums", "bass", "other", "vocals", "guitar", "piano"],
          "download_files": ["htdemucs_ft.yaml"]
        }
      },
      "MDX": {
        "MDX-Net: UVR-MDX-NET-Inst_HQ_3": {
          "filename": "UVR-MDX-NET-Inst_HQ_3.onnx",
          "stems": ["Vocals", "Instrumental"],
          "download_files": ["UVR-MDX-NET-Inst_HQ_3.onnx"]
        }
      }
    }"#;

    #[test]
    fn catalog_parses_and_curates_in_design_order() {
        let models = parse_catalog(SAMPLE);
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].filename, "htdemucs_ft.yaml");
        assert_eq!(models[0].stems.len(), 6);
        let curated = curate(models);
        assert_eq!(curated.len(), CURATED.len());
        assert_eq!(curated[0].filename, "htdemucs_ft.yaml");
        assert_eq!(curated[1].filename, "htdemucs_6s.yaml");
        assert_eq!(curated[1].stems.len(), 6);
    }

    #[test]
    fn catalog_tolerates_logs_before_json() {
        let raw = format!("loading something…\n{SAMPLE}");
        assert_eq!(parse_catalog(&raw).len(), 2);
        assert!(parse_catalog("not json").is_empty());
    }

    #[test]
    fn catalog_drops_entries_that_point_outside_the_models_dir() {
        let raw = r#"{"MDX": {
            "Evil": {"filename": "../../evil.yaml", "stems": ["Vocals"]},
            "Absolute": {"filename": "C:\\evil.yaml", "stems": ["Vocals"]},
            "Ok": {"filename": "ok.yaml", "stems": ["Vocals"]}
        }}"#;
        let models = parse_catalog(raw);
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].filename, "ok.yaml");
    }

    #[test]
    fn percent_reads_curl_and_tqdm() {
        assert_eq!(percent("############### 42.5%"), Some(42.5));
        assert_eq!(percent(" 72%|####   | 12/30"), Some(72.0));
        assert_eq!(percent("100%"), Some(100.0));
        assert_eq!(percent("no number"), None);
    }

    #[test]
    fn the_staged_wav_decodes_back_to_the_same_audio() {
        let path = std::env::temp_dir().join(format!("stemruner-stage-{}.wav", std::process::id()));
        std::fs::write(&path, wav16(44_100, &[0.25, -0.25, 0.5, -0.5])).unwrap();
        let clip = crate::audio::load(&path).unwrap();
        assert_eq!(clip.sample_rate, 44_100);
        assert_eq!(clip.samples.len(), 4);
        assert!((clip.samples[0] - 0.25).abs() < 0.001);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn the_staged_wav_has_a_valid_header_and_pcm_samples() {
        let bytes = wav16(44_100, &[0.0, 1.0, -1.0, 0.5]);
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..16], b"WAVEfmt ");
        assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), 36 + 8);
        assert_eq!(
            u32::from_le_bytes(bytes[24..28].try_into().unwrap()),
            44_100
        );
        assert_eq!(u16::from_le_bytes(bytes[34..36].try_into().unwrap()), 16);
        assert_eq!(i16::from_le_bytes(bytes[44..46].try_into().unwrap()), 0);
        assert_eq!(
            i16::from_le_bytes(bytes[46..48].try_into().unwrap()),
            i16::MAX
        );
        assert_eq!(
            i16::from_le_bytes(bytes[48..50].try_into().unwrap()),
            -i16::MAX
        );
        assert_eq!(bytes.len(), 44 + 8);
    }

    #[test]
    fn demucs_is_cached_only_when_its_weights_are_there() {
        let dir = std::env::temp_dir().join(format!("stemruner-yaml-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("htdemucs_6s.yaml"), "models: ['abc.th']\n").unwrap();
        let model = Model {
            filename: "htdemucs_6s.yaml".into(),
            name: String::new(),
            arch: String::new(),
            stems: Vec::new(),
        };
        let mut s = Stems::default();
        s.set_models_dir(dir.clone());
        assert!(!s.cached(&model), "the yaml alone is not the model");
        std::fs::write(dir.join("abc.th"), b"w").unwrap();
        assert!(s.cached(&model));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_model_folder_is_reused_for_downloads_and_cache_hits() {
        let dir = std::env::temp_dir().join(format!("stemruner-models-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("htdemucs_ft.yaml"), b"x").unwrap();
        let model = Model {
            filename: "htdemucs_ft.yaml".into(),
            name: String::new(),
            arch: String::new(),
            stems: Vec::new(),
        };
        let mut s = Stems::default();
        s.selected = Some("missing.ckpt".into());
        s.set_models_dir(dir.clone());
        assert!(s.cached(&model));
        assert_eq!(s.selected.as_deref(), Some("htdemucs_ft.yaml"));
        s.set_base(dir.join("base"));
        assert_eq!(
            s.models_dir, dir,
            "a chosen model folder outlives a base change"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn directml_only_accelerates_mdx_and_vr() {
        assert!(gpu_supported("UVR-MDX-NET-Inst_HQ_3.onnx"));
        assert!(gpu_supported("2_HP-UVR.pth"));
        assert!(!gpu_supported("htdemucs_ft.yaml"));
        assert!(!gpu_supported("model_bs_roformer_ep_317_sdr_12.9755.ckpt"));
    }

    #[test]
    fn runtime_reports_the_directml_fallbacks() {
        let model = |f: &str| Model {
            filename: f.into(),
            name: String::new(),
            arch: family_arch(f).into(),
            stems: Vec::new(),
        };
        let mut s = Stems::default();
        s.env = None;
        assert_eq!(s.runtime(&model("UVR-MDX-NET-Inst_HQ_3.onnx")), "CPU");
        s.env = Some(EnvInfo {
            variant: "dml".into(),
            created: 0,
        });
        assert_eq!(
            s.runtime(&model("UVR-MDX-NET-Inst_HQ_3.onnx")),
            "GPU · DirectML"
        );
        assert_eq!(
            s.runtime(&model("htdemucs_ft.yaml")),
            "CPU · Demucs no acelera"
        );
        assert_eq!(
            s.runtime(&model("model_bs_roformer_ep_317_sdr_12.9755.ckpt")),
            "CPU · RoFormer no acelera"
        );
    }

    #[test]
    fn an_existing_venv_is_adopted_and_labelled() {
        let dir = std::env::temp_dir().join(format!("stemruner-adopt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".venv").join("Scripts")).unwrap();
        std::fs::File::create(
            dir.join(".venv")
                .join("Scripts")
                .join("audio-separator.exe"),
        )
        .unwrap();
        let model = |f: &str| Model {
            filename: f.into(),
            name: String::new(),
            arch: family_arch(f).into(),
            stems: Vec::new(),
        };
        let mut s = Stems::default();
        s.base = dir.clone();
        assert!(!s.installed());
        assert!(!s.adopt(dir.join("nope")));
        assert!(s.error.is_some());
        assert!(s.adopt(dir.clone()));
        assert!(s.installed());
        assert_eq!(s.gpu(), None);
        s.env.as_mut().unwrap().variant = "rocm".into();
        assert_eq!(s.runtime(&model("htdemucs_ft.yaml")), "GPU · ROCm");
        assert_eq!(
            s.runtime(&model("model_bs_roformer_ep_317_sdr_12.9755.ckpt")),
            "GPU · ROCm"
        );
        assert_eq!(
            s.runtime(&model("UVR-MDX-NET-Inst_HQ_3.onnx")),
            "CPU · MDX (ONNX) sin GPU"
        );
        assert_eq!(s.device_label(), "ROCm");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn six_stems_are_found_on_disk_in_lane_order() {
        let dir = std::env::temp_dir().join(format!("stemruner-lanes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let model = dir.join("stems").join("demo").join("htdemucs_6s");
        std::fs::create_dir_all(&model).unwrap();
        for stem in ["Piano", "Vocals", "Guitar", "Bass", "Other", "Drums"] {
            std::fs::write(model.join(format!("demo ({stem})_htdemucs_6s.flac")), b"x").unwrap();
        }
        // a stray text file in the same folder is not a lane
        std::fs::write(model.join("notes.txt"), b"x").unwrap();
        let mut s = Stems::default();
        s.base = dir.clone();
        let names: Vec<String> = s
            .stem_files(Path::new("demo.mp3"))
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert_eq!(
            names,
            vec!["Vocals", "Drums", "Bass", "Other", "Guitar", "Piano"]
        );
        // a four-stem separation is just as valid: no lane is required
        let four = dir.join("stems").join("demo").join("htdemucs_ft");
        std::fs::create_dir_all(&four).unwrap();
        for stem in ["Vocals", "Drums", "Bass", "Other"] {
            std::fs::write(four.join(format!("demo ({stem}).wav")), b"x").unwrap();
        }
        assert_eq!(
            s.stem_files(Path::new("demo.mp3")).len(),
            6,
            "the six-stem model still wins names"
        );
        assert!(s.stem_files(Path::new("missing.mp3")).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn probe_json_classifies_rocm_cuda_and_cpu() {
        let json = r#"{"cuda":true,"hip":true,"name":"AMD Radeon RX 9070 XT"}"#;
        assert_eq!(
            parse_probe("warning: something\n"),
            ("cpu".into(), String::new())
        );
        assert_eq!(
            parse_probe(&format!("noise\n{json}\n")),
            ("rocm".into(), "AMD Radeon RX 9070 XT".into())
        );
        assert_eq!(
            parse_probe(r#"{"cuda":true,"hip":false,"name":"RTX"}"#).0,
            "cuda"
        );
        assert_eq!(
            parse_probe(r#"{"cuda":false,"hip":false,"name":""}"#).0,
            "cpu"
        );
    }

    #[test]
    fn estimates_follow_the_design() {
        assert_eq!(estimate("htdemucs_ft.yaml"), (2.1, 3.4, "Óptimo"));
        assert_eq!(
            estimate("model_bs_roformer_ep_317_sdr_12.9755.ckpt").2,
            "Ajustado"
        );
        assert_eq!(estimate("UVR-MDX-NET-Inst_HQ_3.onnx").2, "Ligero");
    }

    #[test]
    fn the_estimate_uses_the_median_pace_of_the_same_model_and_device() {
        let mut s = Stems::default();
        s.env = Some(EnvInfo {
            variant: "rocm".into(),
            created: 0,
        });
        let model = s.model().unwrap().filename.clone();
        let rec = |model: &str, device: &str, audio: f64, wall: f64| SepRecord {
            model: model.into(),
            device: device.into(),
            audio_secs: audio,
            wall_secs: wall,
            at: 0,
        };
        s.history = vec![
            rec(&model, "ROCm", 200.0, 200.0),
            rec(&model, "ROCm", 200.0, 200.0),
            rec(&model, "ROCm", 200.0, 2000.0),
            rec(&model, "DirectML", 200.0, 2000.0),
            rec(
                "model_bs_roformer_ep_317_sdr_12.9755.ckpt",
                "ROCm",
                200.0,
                4000.0,
            ),
        ];
        let e = s.estimate(300.0).expect("there are runs to learn from");
        assert_eq!(e.runs, 3, "only this model on this device counts");
        assert!(
            (e.secs - 300.0).abs() < 1.0,
            "median pace is 1x: {}",
            e.secs
        );
    }

    #[test]
    fn outputs_belong_to_the_song_that_was_separated() {
        let mut s = Stems::default();
        s.base = PathBuf::from("C:\\base");
        let here = PathBuf::from("C:\\base\\stems\\Song A\\model\\Vocals.flac");
        assert!(!s.outputs_for(Path::new("C:\\Songs\\Song A.flac")));
        s.outputs = vec![here];
        assert!(s.outputs_for(Path::new("C:\\Songs\\Song A.flac")));
        assert!(!s.outputs_for(Path::new("C:\\Songs\\Song B.flac")));
        s.outputs = vec![PathBuf::from("C:\\base\\stems\\Song A2\\m\\Vocals.flac")];
        assert!(!s.outputs_for(Path::new("C:\\Songs\\Song A.flac")));
    }

    #[test]
    fn the_history_survives_a_round_trip() {
        let dir = std::env::temp_dir().join(format!("stemruner-hist-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut s = Stems::default();
        s.set_base(dir.clone());
        s.save_history();
        s.history.push(SepRecord {
            model: "htdemucs_6s.yaml".into(),
            device: "CPU".into(),
            audio_secs: 12.0,
            wall_secs: 48.0,
            at: 7,
        });
        s.save_history();
        s.history.clear();
        s.load_history();
        assert_eq!(s.history.len(), 1);
        assert_eq!(s.history[0].device, "CPU");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hardware_parses_comma_decimals_and_the_gpu_name() {
        let hw = parse_hardware("31,9|4|AMD Radeon RX 9070 XT|371,7\r\n");
        assert_eq!(hw.ram_gb, 31.9);
        assert_eq!(hw.vram_gb, 4.0);
        assert_eq!(hw.gpu, "AMD Radeon RX 9070 XT");
        assert_eq!(hw.free_gb, 371.7);
        assert_eq!(hw.ram_label(), "32 GB RAM");
    }
}
