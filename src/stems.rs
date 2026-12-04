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
            "RAM desconocida".into()
        }
    }

    pub fn gpu_label(&self) -> String {
        if self.vram_gb > 0.0 {
            format!("{:.0} GB VRAM", self.vram_gb)
        } else {
            "sin GPU detectada".into()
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

enum Msg {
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

impl Stems {
    pub fn set_base(&mut self, base: PathBuf) {
        if self.models_dir == self.base.join("models") {
            self.models_dir = base.join("models");
        }
        self.base = base;
        self.refresh();
        if self.show_install {
            self.hw = hardware(&self.base);
        }
    }

    pub fn installed(&self) -> bool {
        self.env.is_some()
    }

    /// The GPU backend this environment actually has, once known.
    pub fn gpu(&self) -> Option<&'static str> {
        match self.env.as_ref().map(|e| e.variant.as_str()) {
            Some("dml") => Some("DirectML"),
            Some("rocm") => Some("ROCm"),
            Some("cuda") => Some("CUDA"),
            _ => None,
        }
    }

    pub fn dml(&self) -> bool {
        self.gpu() == Some("DirectML")
    }

    /// Whether a model gets the GPU with this backend: DirectML only drives the
    /// ONNX (MDX) and VR models; ROCm/CUDA drive every PyTorch model, not MDX.
    pub fn accelerated(&self, m: &Model) -> bool {
        let arch = family_arch(&m.filename);
        match self.gpu() {
            Some("DirectML") => matches!(arch, "MDX" | "VR"),
            Some(_) => arch != "MDX",
            None => false,
        }
    }

    /// How this model actually runs here.
    pub fn runtime(&self, m: &Model) -> &'static str {
        if self.probing {
            return "Detectando…";
        }
        let arch = family_arch(&m.filename);
        match self.gpu() {
            None => "CPU",
            Some("DirectML") => {
                if self.accelerated(m) {
                    "GPU · DirectML"
                } else if arch == "Demucs" {
                    "CPU · Demucs no acelera"
                } else {
                    "CPU · RoFormer no acelera"
                }
            }
            Some(rt) => {
                if self.accelerated(m) {
                    if rt == "ROCm" {
                        "GPU · ROCm"
                    } else {
                        "GPU · CUDA"
                    }
                } else {
                    "CPU · MDX (ONNX) sin GPU"
                }
            }
        }
    }

    /// The hardware line shown above the model list.
    pub fn device_label(&self) -> String {
        if self.probing {
            return "Detectando el entorno…".into();
        }
        match self.gpu() {
            Some("DirectML") => self.hw.accel_label(),
            Some(rt) => {
                let name = if self.device.is_empty() {
                    &self.hw.gpu
                } else {
                    &self.device
                };
                if name.is_empty() {
                    rt.to_string()
                } else {
                    format!("{name} · {rt}")
                }
            }
            None => "CPU".into(),
        }
    }

    /// Use a venv the user already installed (with a ROCm or CUDA torch, say).
    pub fn adopt(&mut self, dir: PathBuf) -> bool {
        let Some(exe) = exe_in(&dir) else {
            self.error = Some(format!(
                "No encuentro audio-separator.exe en {}",
                dir.display()
            ));
            return false;
        };
        self.external = Some(exe);
        self.env = Some(EnvInfo {
            variant: "existing".into(),
            created: 0,
        });
        self.device.clear();
        self.error = None;
        self.show_install = false;
        self.refresh();
        true
    }

    fn exe(&self) -> Option<PathBuf> {
        if let Some(p) = &self.external {
            return p.exists().then(|| p.clone());
        }
        let p = self
            .base
            .join("env")
            .join("venv")
            .join("Scripts")
            .join("audio-separator.exe");
        p.exists().then_some(p)
    }

    /// Ask the venv's torch which device it can see; importing torch takes seconds.
    fn probe(&mut self) {
        if self.probing || self.rx.is_some() {
            return;
        }
        let Some(py) = self
            .exe()
            .and_then(|exe| exe.parent().map(|d| d.join("python.exe")))
        else {
            return;
        };
        self.probing = true;
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let script = "import json,torch;c=torch.cuda.is_available();print(json.dumps({'cuda':c,'hip':bool(getattr(torch.version,'hip',None)),'name':(torch.cuda.get_device_name(0) if c else '')}))";
            let mut cmd = Command::new(py);
            cmd.args(["-c", &script]);
            let (variant, name) = match hidden(&mut cmd).output() {
                Ok(out) => parse_probe(&String::from_utf8_lossy(&out.stdout)),
                Err(_) => ("cpu".to_string(), String::new()),
            };
            let _ = tx.send(Msg::Probed(variant, name));
        });
    }

    /// Read `env.json` and the catalog the installer wrote, if they are there.
    pub fn refresh(&mut self) {
        if self.external.is_none() {
            let env = self.base.join("env");
            let info = std::fs::read(env.join("env.json"))
                .ok()
                .and_then(|b| serde_json::from_slice::<EnvInfo>(&b).ok());
            let has_exe = env
                .join("venv")
                .join("Scripts")
                .join("audio-separator.exe")
                .exists();
            self.env = info.filter(|_| has_exe);
        }
        let catalog = self.models_dir.join("catalog.json");
        self.models = std::fs::read_to_string(catalog)
            .ok()
            .map(|raw| curate(parse_catalog(&raw)))
            .filter(|m| !m.is_empty())
            .unwrap_or_else(fallback);
        if !self
            .models
            .iter()
            .any(|m| Some(&m.filename) == self.selected.as_ref())
        {
            self.selected = self.models.first().map(|m| m.filename.clone());
        }
    }

    /// Point the app at a folder of models the user already downloaded.
    pub fn set_models_dir(&mut self, dir: PathBuf) {
        self.models_dir = dir;
        self.refresh();
    }

    pub fn open(&mut self) {
        self.refresh();
        self.load_history();
        self.hw = hardware(&self.base);
        self.error = None;
        if self.installed() {
            self.show_separate = true;
            self.show_install = false;
            if self.env.as_ref().is_some_and(|e| e.variant == "existing") {
                self.probe();
            }
        } else {
            self.show_install = true;
            self.show_separate = false;
        }
    }

    pub fn close(&mut self) {
        self.show_install = false;
        self.show_separate = false;
    }

    fn device_key(&self) -> &'static str {
        self.gpu().unwrap_or("CPU")
    }

    fn history_path(&self) -> PathBuf {
        self.base.join("separations.json")
    }

    fn load_history(&mut self) {
        self.history = std::fs::read(self.history_path())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
    }

    fn save_history(&self) {
        if let Ok(bytes) = serde_json::to_vec(&self.history) {
            let _ = std::fs::create_dir_all(&self.base);
            let _ = std::fs::write(self.history_path(), bytes);
        }
    }

    /// How long this song should take with the selected model, from past runs
    /// on the same device: the median pace so one busy-GPU run does not skew it.
    pub fn estimate(&self, audio_secs: f64) -> Option<Estimate> {
        let model = self.model()?;
        if audio_secs <= 0.0 {
            return None;
        }
        let device = self.device_key();
        let mut rates: Vec<f64> = self
            .history
            .iter()
            .filter(|r| r.model == model.filename && r.device == device && r.audio_secs > 0.0)
            .rev()
            .take(5)
            .map(|r| r.wall_secs / r.audio_secs)
            .collect();
        if rates.is_empty() {
            return None;
        }
        let runs = rates.len();
        rates.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        Some(Estimate {
            secs: audio_secs * rates[runs / 2],
            runs,
        })
    }

    /// Seconds since the running separation started, for the "elapsed / total" line.
    pub fn sep_elapsed(&self) -> Option<f64> {
        self.sep_started.map(|t| t.elapsed().as_secs_f64())
    }

    fn record_run(&mut self) {
        let Some(started) = self.sep_started.take() else {
            return;
        };
        let wall = started.elapsed().as_secs_f64();
        if wall <= 0.0 || self.sep_audio <= 0.0 {
            return;
        }
        self.history.push(SepRecord {
            model: self.sep_model.clone(),
            device: self.sep_device.clone(),
            audio_secs: self.sep_audio,
            wall_secs: wall,
            at: crate::library::now(),
        });
        let keep = self.history.len().saturating_sub(20);
        self.history.drain(..keep);
        self.save_history();
    }

    pub fn model(&self) -> Option<&Model> {
        let filename = self.selected.as_deref()?;
        self.models.iter().find(|m| m.filename == filename)
    }

    pub fn visible_models(&self) -> Vec<&Model> {
        let n = self.filter.count();
        self.models
            .iter()
            .filter(|m| n.is_none_or(|n| m.stems.len() == n))
            .collect()
    }

    pub fn cached_count(&self) -> (usize, usize) {
        (
            self.models.iter().filter(|m| self.cached(m)).count(),
            self.models.len(),
        )
    }

    pub fn cached(&self, model: &Model) -> bool {
        let path = self.models_dir.join(&model.filename);
        if !path.exists() {
            return false;
        }
        // Demucs ships a tiny YAML next to the weights it names; the YAML alone
        // does not mean the model is downloaded.
        if model.filename.ends_with(".yaml") {
            if let Ok(text) = std::fs::read_to_string(&path) {
                if let Some(th) = text
                    .split(|c: char| {
                        !(c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
                    })
                    .find(|s| s.ends_with(".th"))
                {
                    return self.models_dir.join(th).exists();
                }
            }
        }
        true
    }

    /// The drums stem of `input` from the last separation, when it is still on disk.
    pub fn drums_stem(&self, input: &Path) -> Option<PathBuf> {
        let song = input.file_stem()?.to_string_lossy().to_string();
        self.outputs
            .iter()
            .find(|p| {
                let file = p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                // stems/<song>/<model>/<song> (drums).flac
                let owner = p
                    .ancestors()
                    .nth(2)
                    .and_then(|a| a.file_name())
                    .map(|n| n.to_string_lossy().to_string());
                file.contains("drum") && owner.as_deref() == Some(song.as_str())
            })
            .cloned()
            .or_else(|| {
                // a separation from an earlier session is only on disk
                self.stem_files(input)
                    .into_iter()
                    .find(|(name, _)| name == "Drums")
                    .map(|(_, path)| path)
            })
    }

    /// Stems already separated for `input`, one per lane, in the usual order
    /// (vocals, drums, bass, other, guitar, piano). With several model folders the
    /// most recently written file of each name wins.
    /// True when some model already wrote a stem file for this song; cheap, safe to call while listing.
    pub fn has_stems(&self, input: &Path) -> bool {
        let Some(song) = input.file_stem() else {
            return false;
        };
        let Ok(dir) = std::fs::read_dir(self.base.join("stems").join(song)) else {
            return false;
        };
        dir.filter_map(|e| e.ok()).any(|e| {
            e.path()
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("flac"))
        })
    }

    pub fn stem_files(&self, input: &Path) -> Vec<(String, PathBuf)> {
        let Some(song) = input.file_stem().map(|s| s.to_string_lossy().to_string()) else {
            return Vec::new();
        };
        let Ok(models) = std::fs::read_dir(self.base.join("stems").join(song)) else {
            return Vec::new();
        };
        let mut found: Vec<(u64, String, PathBuf)> = Vec::new();
        for model in models.flatten() {
            let Ok(files) = std::fs::read_dir(model.path()) else {
                continue;
            };
            for file in files.flatten() {
                let path = file.path();
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if !matches!(ext.as_str(), "flac" | "wav" | "mp3" | "m4a") {
                    continue;
                }
                let at = file
                    .metadata()
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_secs());
                found.push((at, lane_name(&path), path));
            }
        }
        found.sort_by(|a, b| b.0.cmp(&a.0));
        let mut lanes: Vec<(String, PathBuf)> = Vec::new();
        for (_, name, path) in found {
            if !lanes.iter().any(|(seen, _)| *seen == name) {
                lanes.push((name, path));
            }
        }
        lanes.sort_by_key(|(name, _)| lane_rank(name));
        lanes
    }

    /// Start the one-time installation on a worker thread.
    pub fn install(&mut self) {
        if self.busy {
            return;
        }
        let variant = if self.hw.vram_gb >= 2.0 { "dml" } else { "cpu" };
        self.error = None;
        self.busy = true;
        self.step = 0;
        self.pct = 0.0;
        self.note = "Preparando la instalación…".into();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.cancel = Arc::new(AtomicBool::new(false));
        let cancel = self.cancel.clone();
        let base = self.base.clone();
        let models_dir = self.models_dir.clone();
        std::thread::spawn(move || install_worker(base, models_dir, variant, tx, cancel));
    }

    pub fn cancel(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        if self.busy {
            self.note = "Cancelando…".into();
        }
    }

    /// Run the separator on `input` with the picked model, writing FLAC stems under
    /// the base folder.
    pub fn separate(&mut self, input: &Path, audio_secs: f64) {
        if self.separating {
            return;
        }
        let Some(model) = self.model().cloned() else {
            return;
        };
        let Some(exe) = self.exe() else {
            self.show_separate = false;
            self.show_install = true;
            return;
        };
        let use_dml = self.dml() && self.accelerated(&model);
        let out = self
            .base
            .join("stems")
            .join(input.file_stem().unwrap_or_default())
            .join(
                model
                    .filename
                    .trim_end_matches(".yaml")
                    .trim_end_matches(".onnx")
                    .trim_end_matches(".ckpt"),
            );
        self.sep_pct = 0.0;
        self.sep_note = "Preparando el modelo…".into();
        self.sep_est = self.estimate(audio_secs).map(|e| e.secs);
        self.sep_audio = audio_secs;
        self.sep_model = model.filename.clone();
        self.sep_device = self.device_key().to_string();
        self.sep_started = Some(Instant::now());
        self.outputs.clear();
        self.sep_stems = model
            .stems
            .iter()
            .map(|s| (s.clone(), StemState::Queued))
            .collect();
        self.separating = true;
        self.error = None;
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.cancel = Arc::new(AtomicBool::new(false));
        let cancel = self.cancel.clone();
        let models_dir = self.models_dir.clone();
        let input = input.to_path_buf();
        std::thread::spawn(move || {
            separate_worker(SepJob {
                models_dir,
                exe,
                use_dml,
                input,
                out,
                model,
                tx,
                cancel,
            })
        });
    }

    /// Drain worker messages; true when the UI has something new to draw.
    pub fn poll(&mut self, tx: &mut Tx) -> bool {
        let Some(rx) = &self.rx else { return false };
        let msgs: Vec<Msg> = rx.try_iter().collect();
        if msgs.is_empty() {
            if self.busy || self.separating || self.probing {
                tx.wake_after(Duration::from_millis(120));
                // keep drawing while a separation runs so its clock advances
                return self.separating;
            }
            return false;
        }
        let mut done = false;
        for msg in msgs {
            match msg {
                Msg::Progress(step, pct, note) => {
                    self.step = step;
                    self.pct = pct;
                    self.note = note;
                }
                Msg::Installed(env) => {
                    self.env = Some(env);
                    self.busy = false;
                    self.step = 4;
                    self.pct = 100.0;
                    self.note = "Entorno listo.".into();
                    done = true;
                }
                Msg::Probed(variant, name) => {
                    self.probing = false;
                    if let Some(env) = &mut self.env {
                        env.variant = variant;
                    }
                    self.device = name;
                    done = true;
                }
                Msg::Catalog(models) => {
                    self.models = curate(models);
                    if self.selected.is_none() {
                        self.selected = self.models.first().map(|m| m.filename.clone());
                    }
                }
                Msg::Sep(pct, note) => {
                    self.sep_pct = pct;
                    self.sep_note = note;
                }
                Msg::SepStems(stems) => self.sep_stems = stems,
                Msg::SepDone(outputs) => {
                    self.sep_pct = 100.0;
                    self.sep_note = format!("{} pistas escritas.", outputs.len());
                    self.sep_stems
                        .iter_mut()
                        .for_each(|(_, st)| *st = StemState::Done);
                    self.outputs = outputs;
                    self.separating = false;
                    self.record_run();
                    done = true;
                }
                Msg::Fail(e) => {
                    if e == "Cancelado" {
                        self.sep_note = "Separación cancelada.".into();
                        self.note = "Instalación cancelada.".into();
                    } else {
                        self.error = Some(e);
                    }
                    self.sep_started = None;
                    self.sep_est = None;
                    self.busy = false;
                    self.separating = false;
                    self.probing = false;
                    done = true;
                }
            }
        }
        if done {
            self.rx = None;
            self.refresh();
        }
        if self.busy || self.separating || self.probing {
            tx.wake_after(Duration::from_millis(120));
        }
        true
    }
}

/// Lane name from the file audio-separator wrote: `song (Vocals)_model.flac` → `Vocals`.
fn lane_name(path: &Path) -> String {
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
        None => "Pista".to_string(),
    }
}

fn lane_rank(name: &str) -> usize {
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

/// RAM, GPU memory and free space on the base folder's drive, through PowerShell:
/// the app forbids unsafe code, so no Win32 calls here.
fn hardware(base: &Path) -> Hardware {
    let hw = Hardware::default();
    if !cfg!(windows) {
        return hw;
    }
    let drive = base.to_string_lossy();
    let drive = match drive.as_bytes() {
        [letter, b':', ..] => format!("{}:", (*letter as char).to_ascii_uppercase()),
        _ => "C:".to_string(),
    };
    // AdapterRAM is a uint32 and saturates at 4 GB; the driver's registry value has the real size.
    let script = format!(
        "$cs = Get-CimInstance Win32_ComputerSystem; \
         $vc = Get-CimInstance Win32_VideoController | Sort-Object AdapterRAM -Descending | Select-Object -First 1; \
         $vram = $vc.AdapterRAM; \
         $key = Get-ChildItem 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Class\\{{4d36e968-e325-11ce-bfc1-08002be10318}}' -ErrorAction SilentlyContinue | \
         Where-Object {{ $_.PSChildName -like '0*' -and (Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue).DriverDesc -eq $vc.Name }} | \
         Select-Object -First 1; \
         if ($key) {{ $q = (Get-ItemProperty $key.PSPath -ErrorAction SilentlyContinue).'HardwareInformation.qwMemorySize'; if ($q) {{ $vram = $q }} }}; \
         $d = [System.IO.DriveInfo]::new('{drive}\\'); \
         '{{0}}|{{1}}|{{2}}|{{3}}' -f [math]::Round($cs.TotalPhysicalMemory/1GB,1), \
         [math]::Round($vram/1GB,1), $vc.Name, [math]::Round($d.AvailableFreeSpace/1GB,1)"
    );
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
    let Ok(out) = hidden(&mut cmd).output() else {
        return hw;
    };
    parse_hardware(&String::from_utf8_lossy(&out.stdout))
}

/// `ram|vram|gpu|free`, with decimal commas on Spanish locales.
fn parse_hardware(text: &str) -> Hardware {
    let mut hw = Hardware::default();
    let mut parts = text.trim().split('|');
    let num = |v: Option<&str>| {
        v.and_then(|v| v.trim().replace(',', ".").parse::<f32>().ok())
            .unwrap_or(0.0)
    };
    hw.ram_gb = num(parts.next());
    hw.vram_gb = num(parts.next());
    hw.gpu = parts.next().unwrap_or_default().trim().to_string();
    hw.free_gb = num(parts.next());
    hw
}

fn install_worker(
    base: PathBuf,
    models_dir: PathBuf,
    variant: &'static str,
    tx: Sender<Msg>,
    cancel: Arc<AtomicBool>,
) {
    let fail = |tx: &Sender<Msg>, e: String| {
        let _ = tx.send(Msg::Fail(e));
    };
    let env = base.join("env");
    if let Err(e) = std::fs::create_dir_all(&env) {
        return fail(&tx, format!("No se pudo crear {}: {e}", env.display()));
    }
    let python = env.join("python").join("python.exe");

    // 1. Python portable
    if !python.exists() {
        let tar = env.join("python.tar.gz");
        if !tar.exists() {
            let _ = tx.send(Msg::Progress(
                0,
                0.0,
                format!("Descargando Python {PYTHON_VERSION} portable…"),
            ));
            let mut cmd = Command::new("curl.exe");
            cmd.args(["-L", "-#", "--fail", "--retry", "2", "-o"]);
            cmd.arg(&tar).arg(PYTHON_URL);
            let r = stream(cmd, &cancel, |line| {
                if let Some(p) = percent(line) {
                    let _ = tx.send(Msg::Progress(
                        0,
                        35.0 * p / 100.0,
                        format!("Descargando Python {PYTHON_VERSION} portable… {p:.0}%"),
                    ));
                }
            });
            if let Err(e) = r {
                return fail(&tx, format!("No se pudo descargar Python: {e}"));
            }
        }
        let _ = tx.send(Msg::Progress(1, 36.0, "Extrayendo Python portable…".into()));
        let mut cmd = Command::new("tar.exe");
        cmd.args(["-xf"]).arg(&tar).arg("-C").arg(&env);
        if let Err(e) = stream(cmd, &cancel, |_| {}) {
            return fail(&tx, format!("No se pudo extraer Python: {e}"));
        }
        let _ = std::fs::remove_file(&tar);
    }

    // 2. venv
    let _ = tx.send(Msg::Progress(
        2,
        40.0,
        "Creando el entorno aislado (venv)…".into(),
    ));
    let mut cmd = Command::new(&python);
    cmd.args(["-m", "venv"]).arg(env.join("venv"));
    if let Err(e) = stream(cmd, &cancel, |_| {}) {
        return fail(&tx, format!("No se pudo crear el venv: {e}"));
    }
    let pip = env.join("venv").join("Scripts").join("python.exe");

    // 3. audio-separator + PyTorch
    let extra = if variant == "dml" {
        "audio-separator[dml]"
    } else {
        "audio-separator[cpu]"
    };
    let _ = tx.send(Msg::Progress(
        3,
        45.0,
        format!("Instalando {extra} y PyTorch…"),
    ));
    let mut cmd = Command::new(&pip);
    cmd.args([
        "-m",
        "pip",
        "install",
        "--disable-pip-version-check",
        "--progress-bar",
        "off",
    ])
    .arg(extra);
    let mut lines = 0.0f32;
    let r = stream(cmd, &cancel, |line| {
        if line.is_empty() {
            return;
        }
        lines += 1.0;
        let pct = (45.0 + (lines * 0.25).min(42.0)).min(87.0);
        let note: String = line.chars().take(90).collect();
        let _ = tx.send(Msg::Progress(3, pct, note));
    });
    if let Err(e) = r {
        return fail(&tx, format!("pip falló: {e}"));
    }

    // 4. JSON catalog
    let _ = tx.send(Msg::Progress(
        4,
        90.0,
        "Cargando el catálogo de modelos…".into(),
    ));
    let exe = env.join("venv").join("Scripts").join("audio-separator.exe");
    let mut cmd = Command::new(&exe);
    cmd.args(["-l", "--list_format", "json"]);
    let raw = match hidden(&mut cmd).output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr);
            let last = err.lines().last().unwrap_or("sin salida");
            return fail(&tx, format!("El catálogo falló: {last}"));
        }
        Err(e) => return fail(&tx, format!("No se pudo ejecutar audio-separator: {e}")),
    };
    let models = parse_catalog(&raw);
    let dir = models_dir;
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return fail(&tx, format!("No se pudo crear {}: {e}", dir.display()));
    }
    if let Err(e) = std::fs::write(dir.join("catalog.json"), &raw) {
        return fail(&tx, format!("No se pudo guardar el catálogo: {e}"));
    }
    let info = EnvInfo {
        variant: variant.into(),
        created: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
    };
    let json = match serde_json::to_vec_pretty(&info) {
        Ok(json) => json,
        Err(e) => return fail(&tx, format!("No se pudo guardar el entorno: {e}")),
    };
    if let Err(e) = std::fs::write(env.join("env.json"), json) {
        return fail(&tx, format!("No se pudo guardar el entorno: {e}"));
    }
    let _ = tx.send(Msg::Catalog(models));
    let _ = tx.send(Msg::Installed(info));
}

/// One separation run, as handed to its worker thread.
struct SepJob {
    models_dir: PathBuf,
    exe: PathBuf,
    use_dml: bool,
    input: PathBuf,
    out: PathBuf,
    model: Model,
    tx: Sender<Msg>,
    cancel: Arc<AtomicBool>,
}

fn separate_worker(job: SepJob) {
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
    let _ = tx.send(Msg::Sep(0.0, "Preparando el audio.".into()));
    let source = match stage_audio(&input) {
        Ok(path) => path,
        Err(e) => {
            let _ = tx.send(Msg::Fail(format!("No se pudo leer el audio: {e}")));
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
            let _ = tx.send(Msg::Sep(p.clamp(0.0, 99.0), "Procesando…".into()));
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
            let _ = tx.send(Msg::Sep(99.0, "Escribiendo las pistas…".into()));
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
            "La separación terminó sin escribir pistas.".into(),
        ));
        return;
    }
    let _ = tx.send(Msg::SepDone(outputs));
}

/// Decode the song ourselves into a plain WAV before separating: the libsndfile
/// builds audio-separator ships choke on some valid MP3s with "Unspecified
/// internal error", and our symphonia decoder already reads them.
fn stage_audio(input: &Path) -> Result<PathBuf, String> {
    let clip = crate::audio::load(input)?;
    if clip.samples.len() * 2 > u32::MAX as usize - 44 {
        return Err("el audio es demasiado largo para un WAV de 32 bits".into());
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
fn wav16(rate: u32, samples: &[f32]) -> Vec<u8> {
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

/// Run `cmd`, feeding each stderr line to `on_line`; kills it when cancelled.
/// stdout is discarded: piping it without reading deadlocks on a full pipe.
fn stream(
    mut cmd: Command,
    cancel: &AtomicBool,
    mut on_line: impl FnMut(&str),
) -> Result<(), String> {
    let mut child = hidden(&mut cmd)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut pipe = child.stderr.take().ok_or("sin stderr")?;
    let mut buf = [0u8; 1024];
    let mut acc = String::new();
    let mut last = String::new();
    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Cancelado".into());
        }
        let n = pipe.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        acc.push_str(&String::from_utf8_lossy(&buf[..n]));
        while let Some(i) = acc.find(['\r', '\n']) {
            let line = acc[..i].trim().to_string();
            acc.drain(..=i);
            if !line.is_empty() {
                last = line.clone();
                on_line(&line);
            }
        }
    }
    if !acc.trim().is_empty() {
        on_line(acc.trim());
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(if last.is_empty() {
            format!("código {status}")
        } else {
            last
        })
    }
}

fn percent(line: &str) -> Option<f32> {
    let at = line.find('%')?;
    let num: String = line[..at]
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
        .collect::<String>()
        .chars()
        .rev()
        .collect::<String>()
        .replace(',', ".");
    num.parse().ok()
}

fn hidden(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

/// `audio-separator.exe` inside a venv the user picked, or the folder itself.
fn exe_in(dir: &Path) -> Option<PathBuf> {
    [
        dir.join("Scripts").join("audio-separator.exe"),
        dir.join("audio-separator.exe"),
        dir.join(".venv")
            .join("Scripts")
            .join("audio-separator.exe"),
        dir.join("venv").join("Scripts").join("audio-separator.exe"),
    ]
    .into_iter()
    .find(|p| p.exists())
}

/// `{"cuda":true,"hip":true,"name":"…"}` → ("rocm", name).
fn parse_probe(text: &str) -> (String, String) {
    for line in text.lines().rev() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line.trim()) else {
            continue;
        };
        let hip = v["hip"].as_bool().unwrap_or(false);
        let cuda = v["cuda"].as_bool().unwrap_or(false);
        let name = v["name"].as_str().unwrap_or_default().to_string();
        let variant = if hip {
            "rocm"
        } else if cuda {
            "cuda"
        } else {
            "cpu"
        };
        return (variant.to_string(), name);
    }
    ("cpu".to_string(), String::new())
}

fn fallback() -> Vec<Model> {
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
fn safe_filename(name: &str) -> bool {
    std::path::Path::new(name)
        .file_name()
        .and_then(|f| f.to_str())
        == Some(name)
}

fn infer_stems(filename: &str) -> &'static [&'static str] {
    let f = filename.to_ascii_lowercase();
    if f.contains("htdemucs_6s") {
        &["Vocals", "Drums", "Bass", "Guitar", "Piano", "Other"]
    } else if f.contains("htdemucs") {
        &["Vocals", "Drums", "Bass", "Other"]
    } else {
        &["Vocals", "Instrumental"]
    }
}

fn curate(all: Vec<Model>) -> Vec<Model> {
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

fn family_arch(filename: &str) -> &'static str {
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
fn gpu_supported(filename: &str) -> bool {
    matches!(family_arch(filename), "MDX" | "VR")
}

fn family_name(filename: &str) -> &'static str {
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
