use super::*;

// Subprocess plumbing: stream, percent, hidden, exe_in.
/// Internal sentinel: the worker was cancelled; never shown as is.
pub(crate) const CANCELLED: &str = "cancelled";

/// Run `cmd`, feeding each stderr line to `on_line`; kills it when cancelled.
/// stdout is discarded: piping it without reading deadlocks on a full pipe.
pub(crate) fn stream(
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
            return Err(CANCELLED.into());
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
            t!("código %{status}", status = status).to_string()
        } else {
            last
        })
    }
}

pub(crate) fn percent(line: &str) -> Option<f32> {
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

pub(crate) fn hidden(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

/// `audio-separator.exe` inside a venv the user picked, or the folder itself.
pub(crate) fn exe_in(dir: &Path) -> Option<PathBuf> {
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

pub(crate) fn install_worker(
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
        return fail(&tx, t!("No se pudo crear %{dir}: %{e}", dir = env.display(), e = e).to_string());
    }
    let python = env.join("python").join("python.exe");

    // 1. Python portable
    if !python.exists() {
        let tar = env.join("python.tar.gz");
        if !tar.exists() {
            let _ = tx.send(Msg::Progress(
                0,
                0.0,
                t!("Descargando Python %{version} portable…", version = PYTHON_VERSION).to_string(),
            ));
            let mut cmd = Command::new("curl.exe");
            cmd.args(["-L", "-#", "--fail", "--retry", "2", "-o"]);
            cmd.arg(&tar).arg(PYTHON_URL);
            let r = stream(cmd, &cancel, |line| {
                if let Some(p) = percent(line) {
                    let _ = tx.send(Msg::Progress(
                        0,
                        35.0 * p / 100.0,
                        t!(
                "Descargando Python %{version} portable… %{p}%",
                version = PYTHON_VERSION,
                p = format!("{p:.0}")
            ).to_string(),
                    ));
                }
            });
            if let Err(e) = r {
                return fail(&tx, t!("No se pudo descargar Python: %{e}", e = e).to_string());
            }
        }
        let _ = tx.send(Msg::Progress(1, 36.0, t!("Extrayendo Python portable…").to_string()));
        let mut cmd = Command::new("tar.exe");
        cmd.args(["-xf"]).arg(&tar).arg("-C").arg(&env);
        if let Err(e) = stream(cmd, &cancel, |_| {}) {
            return fail(&tx, t!("No se pudo extraer Python: %{e}", e = e).to_string());
        }
        let _ = std::fs::remove_file(&tar);
    }

    // 2. venv
    let _ = tx.send(Msg::Progress(
        2,
        40.0,
        t!("Creando el entorno aislado (venv)…").to_string(),
    ));
    let mut cmd = Command::new(&python);
    cmd.args(["-m", "venv"]).arg(env.join("venv"));
    if let Err(e) = stream(cmd, &cancel, |_| {}) {
        return fail(&tx, t!("No se pudo crear el venv: %{e}", e = e).to_string());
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
        t!("Instalando %{extra} y PyTorch…", extra = extra).to_string(),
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
        return fail(&tx, t!("pip falló: %{e}", e = e).to_string());
    }

    // 4. JSON catalog
    let _ = tx.send(Msg::Progress(
        4,
        90.0,
        t!("Cargando el catálogo de modelos…").to_string(),
    ));
    let exe = env.join("venv").join("Scripts").join("audio-separator.exe");
    let mut cmd = Command::new(&exe);
    cmd.args(["-l", "--list_format", "json"]);
    let raw = match hidden(&mut cmd).output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr);
            let last = err.lines().last().unwrap_or("sin salida");
            return fail(&tx, t!("El catálogo falló: %{last}", last = last).to_string());
        }
        Err(e) => return fail(&tx, t!("No se pudo ejecutar audio-separator: %{e}", e = e).to_string()),
    };
    let models = parse_catalog(&raw);
    let dir = models_dir;
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return fail(&tx, t!("No se pudo crear %{dir}: %{e}", dir = dir.display(), e = e).to_string());
    }
    if let Err(e) = std::fs::write(dir.join("catalog.json"), &raw) {
        return fail(&tx, t!("No se pudo guardar el catálogo: %{e}", e = e).to_string());
    }
    let info = EnvInfo {
        variant: variant.into(),
        created: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
    };
    let json = match serde_json::to_vec_pretty(&info) {
        Ok(json) => json,
        Err(e) => return fail(&tx, t!("No se pudo guardar el entorno: %{e}", e = e).to_string()),
    };
    if let Err(e) = std::fs::write(env.join("env.json"), json) {
        return fail(&tx, t!("No se pudo guardar el entorno: %{e}", e = e).to_string());
    }
    let _ = tx.send(Msg::Catalog(models));
    let _ = tx.send(Msg::Installed(info));
}
