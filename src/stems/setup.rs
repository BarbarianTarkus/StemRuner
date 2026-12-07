use super::*;

impl Stems {
    pub(crate) fn set_base(&mut self, base: PathBuf) {
        if self.models_dir == self.base.join("models") {
            self.models_dir = base.join("models");
        }
        self.base = base;
        self.refresh();
        if self.show_install {
            self.hw = hardware(&self.base);
        }
    }

    pub(crate) fn installed(&self) -> bool {
        self.env.is_some()
    }

    /// The GPU backend this environment actually has, once known.
    pub(crate) fn gpu(&self) -> Option<&'static str> {
        match self.env.as_ref().map(|e| e.variant.as_str()) {
            Some("dml") => Some("DirectML"),
            Some("rocm") => Some("ROCm"),
            Some("cuda") => Some("CUDA"),
            _ => None,
        }
    }

    pub(crate) fn dml(&self) -> bool {
        self.gpu() == Some("DirectML")
    }

    /// Whether a model gets the GPU with this backend: DirectML only drives the
    /// ONNX (MDX) and VR models; ROCm/CUDA drive every PyTorch model, not MDX.
    pub(crate) fn accelerated(&self, m: &Model) -> bool {
        let arch = family_arch(&m.filename);
        match self.gpu() {
            Some("DirectML") => matches!(arch, "MDX" | "VR"),
            Some(_) => arch != "MDX",
            None => false,
        }
    }

    /// How this model actually runs here.
    pub(crate) fn runtime(&self, m: &Model) -> &'static str {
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

    /// The runtime line translated for display.
    pub(crate) fn runtime_label(&self, m: &Model) -> String {
        t!(self.runtime(m)).to_string()
    }

    /// The hardware line shown above the model list.
    pub(crate) fn device_label(&self) -> String {
        if self.probing {
            return t!("Detectando el entorno…").to_string();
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
    pub(crate) fn adopt(&mut self, dir: PathBuf) -> bool {
        let Some(exe) = exe_in(&dir) else {
            self.error = Some(t!("No encuentro audio-separator.exe en %{dir}", dir = dir.display()).to_string());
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

    pub(crate) fn exe(&self) -> Option<PathBuf> {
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
    pub(crate) fn probe(&mut self) {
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
    pub(crate) fn refresh(&mut self) {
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
    pub(crate) fn set_models_dir(&mut self, dir: PathBuf) {
        self.models_dir = dir;
        self.refresh();
    }

    pub(crate) fn open(&mut self) {
        self.refresh();
        self.load_history();
        self.hw = hardware(&self.base);
        self.error = None;
        if self.installed() {
            self.show_separate = true;
            self.show_install = false;
            self.start_usage();
            if self.env.as_ref().is_some_and(|e| e.variant == "existing") {
                self.probe();
            }
        } else {
            self.show_install = true;
            self.show_separate = false;
        }
    }

    pub(crate) fn close(&mut self) {
        self.show_install = false;
        self.show_separate = false;
        self.stop_usage();
    }

    pub(crate) fn device_key(&self) -> &'static str {
        self.gpu().unwrap_or("CPU")
    }
}
