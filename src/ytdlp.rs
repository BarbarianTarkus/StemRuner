//! yt-dlp: find the CLI in PATH and download a song from a URL.

use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use rune::TextEdit;

use crate::stems::{CANCELLED, hidden};

/// The extensions a downloaded song can have and the player can decode.
pub const SONG_EXTENSIONS: [&str; 7] = ["m4a", "mp3", "flac", "wav", "mp4", "m4v", "mov"];

/// The official Windows binary of the latest yt-dlp release.
pub const RELEASE_EXE: &str =
    "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";
/// The release's list of SHA-256 hashes, checked before installing.
const RELEASE_SUMS: &str =
    "https://github.com/yt-dlp/yt-dlp/releases/latest/download/SHA2-256SUMS";
/// For the "more information" link.
pub const REPO_URL: &str = "https://github.com/yt-dlp/yt-dlp";

/// The app-local folder for the portable yt-dlp; it never touches PATH.
pub fn managed_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("StemRuner")
        .join("bin")
}

pub fn managed_exe() -> PathBuf {
    managed_dir().join("yt-dlp.exe")
}

/// Where downloads go when the user has not picked another folder.
pub fn default_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .map(|home| home.join("Downloads"))
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("StemRuner")
}

/// A URL the downloader accepts: http or https, no spaces.
pub fn is_url(url: &str) -> bool {
    let url = url.trim().to_ascii_lowercase();
    (url.starts_with("http://") || url.starts_with("https://"))
        && url.len() > 8
        && !url.contains(char::is_whitespace)
}

/// A song file in `dir` that the player can decode.
pub fn songs_in(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file())
        .filter(|p| {
            p.extension().is_some_and(|ext| {
                SONG_EXTENSIONS
                    .iter()
                    .any(|known| ext.eq_ignore_ascii_case(known))
            })
        })
        .collect()
}

/// The downloader: the executable found in PATH, and the one running download.
pub struct YtDlp {
    pub exe: Option<PathBuf>,
    pub version: Option<String>,
    /// ffmpeg, needed only to merge video and audio.
    pub ffmpeg: Option<PathBuf>,
    pub ffmpeg_version: Option<String>,
    pub finding: bool,
    /// The app is downloading its own copy of yt-dlp.
    pub installing: bool,
    pub install_pct: f32,
    pub install_note: String,
    pub install_error: Option<String>,
    /// Where the songs land, from the settings or the default folder.
    pub dir: PathBuf,
    /// The download panel is open.
    pub open: bool,
    pub url: TextEdit,
    pub busy: bool,
    /// 0..=1, the download's own progress.
    pub pct: f32,
    pub note: String,
    pub error: Option<String>,
    /// Files a finished download added, drained by `poll`.
    pub(crate) done: Option<Vec<PathBuf>>,
    rx: Option<Receiver<Msg>>,
    cancel: Arc<AtomicBool>,
}

/// What the background check found in PATH.
pub(crate) struct Tools {
    pub ytdlp: Option<(PathBuf, String)>,
    pub ffmpeg: Option<(PathBuf, String)>,
}

pub(crate) enum Msg {
    Found(Tools),
    Install(f32, String),
    Installed(PathBuf, String),
    InstallFail(String),
    Progress(f32, String),
    Done(Vec<PathBuf>),
    Fail(String),
}

impl Default for YtDlp {
    fn default() -> Self {
        Self {
            exe: None,
            version: None,
            ffmpeg: None,
            ffmpeg_version: None,
            finding: false,
            installing: false,
            install_pct: 0.0,
            install_note: String::new(),
            install_error: None,
            dir: default_dir(),
            open: false,
            url: TextEdit::new(""),
            busy: false,
            pct: 0.0,
            note: String::new(),
            error: None,
            done: None,
            rx: None,
            cancel: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl YtDlp {
    /// Downloads and verifies the latest yt-dlp.exe into the app folder.
    pub fn install(&mut self) {
        if self.installing || self.busy || self.finding {
            return;
        }
        if !cfg!(windows) {
            self.install_error = Some(
                t!("La instalación automática solo está disponible en Windows.").to_string(),
            );
            return;
        }
        self.installing = true;
        self.install_pct = 0.0;
        self.install_note = t!("Descargando yt-dlp…").to_string();
        self.install_error = None;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || install_worker(tx));
        self.rx = Some(rx);
    }

    /// Looks for yt-dlp in PATH off the UI thread; the answer arrives in `poll`.
    pub fn check(&mut self) {
        if self.busy || self.finding || self.installing {
            return;
        }
        self.finding = true;
        self.error = None;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Found(find()));
        });
        self.rx = Some(rx);
    }

    /// Starts the download of the URL in the panel; video needs ffmpeg.
    pub fn start(&mut self, video: bool) {
        let url = self.url.text.trim().to_string();
        if self.busy || self.finding || self.installing {
            return;
        }
        if !is_url(&url) {
            self.error = Some(t!("Escribe una dirección http o https válida.").to_string());
            return;
        }
        let Some(exe) = self.exe.clone() else {
            self.error = Some(t!("yt-dlp no está en el PATH.").to_string());
            return;
        };
        let ffmpeg = if video {
            let Some(ffmpeg) = self.ffmpeg.clone() else {
                self.error = Some(
                    t!("Vídeo MP4 necesita ffmpeg en el PATH; instálalo y vuelve a comprobarlo.")
                        .to_string(),
                );
                return;
            };
            Some(ffmpeg)
        } else {
            None
        };
        let dir = self.dir.clone();
        if let Err(e) = std::fs::create_dir_all(&dir) {
            self.error = Some(
                t!(
                    "No se pudo crear %{dir}: %{e}",
                    dir = dir.display(),
                    e = e
                )
                .to_string(),
            );
            return;
        }
        self.cancel.store(false, Ordering::Relaxed);
        self.busy = true;
        self.pct = 0.0;
        self.note = t!("Obteniendo información…").to_string();
        self.error = None;
        let cancel = self.cancel.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || download_worker(exe, url, dir, video, ffmpeg, tx, cancel));
        self.rx = Some(rx);
    }

    pub fn cancel(&mut self) {
        if !self.busy {
            return;
        }
        self.cancel.store(true, Ordering::Relaxed);
        self.note = t!("Cancelando…").to_string();
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    /// Applies whatever the worker sent; `true` when anything changed.
    pub fn poll(&mut self) -> bool {
        let Some(rx) = self.rx.take() else {
            return false;
        };
        let mut dirty = false;
        loop {
            match rx.try_recv() {
                Ok(Msg::Found(tools)) => {
                    self.finding = false;
                    self.exe = tools.ytdlp.as_ref().map(|(exe, _)| exe.clone());
                    self.version = tools.ytdlp.map(|(_, version)| version);
                    self.ffmpeg = tools.ffmpeg.as_ref().map(|(exe, _)| exe.clone());
                    self.ffmpeg_version = tools.ffmpeg.map(|(_, version)| version);
                    dirty = true;
                }
                Ok(Msg::Install(pct, note)) => {
                    self.install_pct = pct.clamp(0.0, 1.0);
                    self.install_note = note;
                    dirty = true;
                }
                Ok(Msg::Installed(exe, version)) => {
                    self.installing = false;
                    self.install_pct = 1.0;
                    self.install_error = None;
                    self.exe = Some(exe);
                    self.version = Some(version);
                    dirty = true;
                }
                Ok(Msg::InstallFail(e)) => {
                    self.installing = false;
                    self.install_error = Some(e);
                    dirty = true;
                }
                Ok(Msg::Progress(pct, note)) => {
                    self.pct = pct.clamp(0.0, 1.0);
                    self.note = note;
                    dirty = true;
                }
                Ok(Msg::Done(files)) => {
                    self.busy = false;
                    self.pct = 1.0;
                    self.note = t!("Descarga completada.").to_string();
                    self.done = Some(files);
                    dirty = true;
                }
                Ok(Msg::Fail(e)) => {
                    self.busy = false;
                    if e == CANCELLED {
                        self.note = t!("Descarga cancelada.").to_string();
                    } else {
                        self.error = Some(e);
                        self.note.clear();
                    }
                    dirty = true;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.busy = false;
                    self.finding = false;
                    self.installing = false;
                    dirty = true;
                    break;
                }
            }
        }
        if self.busy || self.finding || self.installing {
            self.rx = Some(rx);
        }
        dirty
    }
}

/// Runs `yt-dlp --version` and `ffmpeg -version`, and resolves them in PATH.
fn find() -> Tools {
    Tools {
        // PATH first, then the app's own portable copy.
        ytdlp: tool("yt-dlp", "--version").or_else(|| version_at(&managed_exe())),
        ffmpeg: tool("ffmpeg", "-version").map(|(exe, line)| {
            let version = line
                .strip_prefix("ffmpeg version ")
                .unwrap_or(line.as_str())
                .split_whitespace()
                .next()
                .unwrap_or(line.as_str())
                .to_string();
            (exe, version)
        }),
    }
}

/// The executable's path and the first line of its output.
fn tool(name: &str, arg: &str) -> Option<(PathBuf, String)> {
    let mut cmd = Command::new(name);
    cmd.arg(arg);
    let out = hidden(&mut cmd).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let version = stdout
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())?
        .to_string();
    let exe = where_tool(name).unwrap_or_else(|| PathBuf::from(name));
    Some((exe, version))
}

/// The path `where.exe` reports for a tool, for the settings to show.
fn where_tool(name: &str) -> Option<PathBuf> {
    let mut cmd = Command::new("where.exe");
    cmd.arg(name);
    let out = hidden(&mut cmd).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let path = stdout
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())?;
    Some(PathBuf::from(path))
}

/// The version of a yt-dlp executable at a known path, if it runs.
fn version_at(exe: &Path) -> Option<(PathBuf, String)> {
    if !exe.is_file() {
        return None;
    }
    version_of(exe).map(|version| (exe.to_path_buf(), version))
}

/// Runs `exe --version` and returns its first output line.
fn version_of(exe: &Path) -> Option<String> {
    let mut cmd = Command::new(exe);
    cmd.arg("--version");
    let out = hidden(&mut cmd).output().ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_string)
}

/// Downloads, verifies and installs the official yt-dlp.exe, reporting progress.
fn install_worker(tx: Sender<Msg>) {
    let dir = managed_dir();
    let stamp = std::process::id();
    let tmp = dir.join(format!("yt-dlp-{stamp}.exe"));
    let sums = dir.join(format!("SHA2-256SUMS-{stamp}.txt"));
    let result = install_into(&dir, &tmp, &sums, &tx);
    let _ = std::fs::remove_file(&tmp);
    let _ = std::fs::remove_file(&sums);
    match result {
        Ok((exe, version)) => {
            let _ = tx.send(Msg::Installed(exe, version));
        }
        Err(e) if e != CANCELLED => {
            let _ = tx.send(Msg::InstallFail(e));
        }
        Err(_) => {}
    }
}

fn install_into(
    dir: &Path,
    tmp: &Path,
    sums: &Path,
    tx: &Sender<Msg>,
) -> Result<(PathBuf, String), String> {
    std::fs::create_dir_all(dir)
        .map_err(|e| t!("No se pudo crear %{dir}: %{e}", dir = dir.display(), e = e).to_string())?;
    let cancel = AtomicBool::new(false);
    let _ = tx.send(Msg::Install(
        0.0,
        t!("Descargando la lista de comprobación…").to_string(),
    ));
    curl(RELEASE_SUMS, sums, &cancel, |_| {})?;
    let text = std::fs::read_to_string(sums)
        .map_err(|e| t!("No se pudo leer la lista de comprobación: %{e}", e = e).to_string())?;
    let expected = parse_sums(&text, "yt-dlp.exe")
        .ok_or_else(|| t!("La lista de comprobación no incluye yt-dlp.exe.").to_string())?;
    let _ = tx.send(Msg::Install(
        0.02,
        t!("Descargando yt-dlp…").to_string(),
    ));
    curl(RELEASE_EXE, tmp, &cancel, |pct| {
        let _ = tx.send(Msg::Install(
            0.02 + 0.9 * pct / 100.0,
            t!(
                "Descargando yt-dlp… %{pct}%",
                pct = format!("{pct:.0}")
            )
            .to_string(),
        ));
    })?;
    let _ = tx.send(Msg::Install(
        0.94,
        t!("Comprobando la descarga…").to_string(),
    ));
    let actual = sha256(tmp)?;
    if actual != expected {
        return Err(t!("La descarga no coincide con el hash oficial de yt-dlp.").to_string());
    }
    let version = version_of(tmp)
        .ok_or_else(|| t!("El yt-dlp descargado no se pudo ejecutar.").to_string())?;
    let exe = managed_exe();
    std::fs::rename(tmp, &exe)
        .map_err(|e| t!("No se pudo instalar yt-dlp: %{e}", e = e).to_string())?;
    let _ = tx.send(Msg::Install(1.0, t!("yt-dlp instalado.").to_string()));
    Ok((exe, version))
}

/// Downloads `url` to `out`, reporting curl's progress bar percentage.
fn curl(
    url: &str,
    out: &Path,
    cancel: &AtomicBool,
    mut on_pct: impl FnMut(f32),
) -> Result<(), String> {
    let mut cmd = Command::new("curl.exe");
    cmd.args([
        "--fail",
        "--location",
        "--retry",
        "2",
        "--progress-bar",
        "--output",
    ])
    .arg(out)
    .arg(url);
    crate::stems::stream(cmd, cancel, |line| {
        if let Some(pct) = crate::stems::percent(line) {
            on_pct(pct);
        }
    })
}

/// The hash `SHA2-256SUMS` gives for `name`, lowercase, if listed.
fn parse_sums(text: &str, name: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let file = parts.next()?.trim_start_matches('*');
        (file == name && hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()))
            .then(|| hash.to_ascii_lowercase())
    })
}

/// SHA-256 of a file, via `certutil`, which ships with Windows.
fn sha256(path: &Path) -> Result<String, String> {
    let mut cmd = Command::new("certutil.exe");
    cmd.args(["-hashfile"]).arg(path).arg("SHA256");
    let out = hidden(&mut cmd)
        .output()
        .map_err(|e| t!("No se pudo calcular el hash: %{e}", e = e).to_string())?;
    if !out.status.success() {
        return Err(t!("No se pudo calcular el hash de la descarga.").to_string());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines()
        .map(|line| {
            line.chars()
                .filter(char::is_ascii_hexdigit)
                .collect::<String>()
        })
        .find(|hash| hash.len() == 64)
        .map(|hash| hash.to_ascii_lowercase())
        .ok_or_else(|| t!("No se pudo calcular el hash de la descarga.").to_string())
}

/// The download command: audio, or an MP4 video merged with its audio.
fn command(
    exe: &Path,
    url: &str,
    dir: &Path,
    video: bool,
    ffmpeg: Option<&Path>,
) -> Command {
    let mut cmd = Command::new(exe);
    cmd.arg("--no-playlist")
        .arg("--playlist-items")
        .arg("1")
        .arg("--newline")
        .arg("--no-mtime");
    if video {
        // H.264/AAC first (the panel plays it everywhere); then the best MP4
        // (AV1/VP9) and, if the URL has no video, the audio alone.
        cmd.arg("-f")
            .arg("bv*[vcodec^=avc1][ext=mp4]+ba[acodec^=mp4a]/bv*[ext=mp4]+ba[ext=m4a]/b[ext=mp4]/bestaudio[ext=m4a]/bestaudio[ext=mp3]")
            .arg("--merge-output-format")
            .arg("mp4");
        if let Some(dir) = ffmpeg.and_then(Path::parent) {
            cmd.arg("--ffmpeg-location").arg(dir);
        }
    } else {
        cmd.arg("-f")
            .arg("bestaudio[ext=m4a]/bestaudio[ext=mp3]/bestaudio[ext=flac]");
    }
    cmd.arg("-P")
        .arg(dir)
        .arg("-o")
        .arg("%(title).120B [%(id)s].%(ext)s")
        .arg("--")
        .arg(url);
    cmd
}

fn download_worker(
    exe: PathBuf,
    url: String,
    dir: PathBuf,
    video: bool,
    ffmpeg: Option<PathBuf>,
    tx: Sender<Msg>,
    cancel: Arc<AtomicBool>,
) {
    let before: HashSet<PathBuf> = songs_in(&dir).into_iter().collect();
    let _ = tx.send(Msg::Progress(
        0.0,
        t!("Obteniendo información…").to_string(),
    ));
    let mut cmd = command(&exe, &url, &dir, video, ffmpeg.as_deref());
    let merge_note = if video {
        t!("Mezclando vídeo y audio…").to_string()
    } else {
        t!("Procesando el audio…").to_string()
    };
    let result = run(&mut cmd, &cancel, |line| {
        if let Some(pct) = crate::stems::percent(line) {
            let _ = tx.send(Msg::Progress(pct / 100.0, t!("Descargando…").to_string()));
        } else if line.starts_with("[Merger]") {
            let _ = tx.send(Msg::Progress(0.99, merge_note.clone()));
        } else if line.starts_with("[ExtractAudio]") {
            let _ = tx.send(Msg::Progress(0.99, t!("Procesando el audio…").to_string()));
        }
    });
    if let Err(e) = result {
        let _ = tx.send(Msg::Fail(e));
        return;
    }
    let mut fresh: Vec<PathBuf> = songs_in(&dir)
        .into_iter()
        .filter(|path| !before.contains(path))
        .collect();
    fresh.sort_by_key(|path| {
        std::fs::metadata(path)
            .and_then(|meta| meta.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH)
    });
    let _ = tx.send(Msg::Done(fresh));
}

/// Run `cmd`, feeding its stdout lines to `on_line` and keeping the stderr tail
/// for the error. Progress goes to stdout, failures to stderr.
fn run(
    cmd: &mut Command,
    cancel: &AtomicBool,
    mut on_line: impl FnMut(&str),
) -> Result<(), String> {
    let mut child = hidden(cmd)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| t!("No se pudo ejecutar yt-dlp: %{e}", e = e).to_string())?;
    let mut out = child.stdout.take().ok_or("sin stdout")?;
    let err = child.stderr.take().ok_or("sin stderr")?;
    let tail: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = tail.clone();
    let reader = std::thread::spawn(move || {
        use std::io::BufRead;
        for line in std::io::BufReader::new(err).lines().map_while(Result::ok) {
            let line = line.trim().to_string();
            if line.is_empty() {
                continue;
            }
            if let Ok(mut lines) = sink.lock() {
                lines.push(line);
                if lines.len() > 20 {
                    lines.remove(0);
                }
            }
        }
    });
    let mut buf = [0u8; 1024];
    let mut acc = String::new();
    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            drop(out);
            let _ = child.wait();
            let _ = reader.join();
            return Err(CANCELLED.into());
        }
        let n = out.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        acc.push_str(&String::from_utf8_lossy(&buf[..n]));
        while let Some(i) = acc.find(['\r', '\n']) {
            let line = acc[..i].trim().to_string();
            acc.drain(..=i);
            if !line.is_empty() {
                on_line(&line);
            }
        }
    }
    if !acc.trim().is_empty() {
        on_line(acc.trim());
    }
    drop(out);
    let _ = reader.join();
    let status = child.wait().map_err(|e| e.to_string())?;
    if status.success() {
        return Ok(());
    }
    let last = tail
        .lock()
        .ok()
        .and_then(|lines| lines.last().cloned())
        .unwrap_or_default();
    Err(if last.is_empty() {
        t!("yt-dlp terminó con %{status}", status = status).to_string()
    } else {
        last
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_http_urls_are_accepted() {
        assert!(is_url("https://www.youtube.com/watch?v=abc"));
        assert!(is_url(" http://example.com/song "));
        assert!(!is_url(""));
        assert!(!is_url("www.youtube.com/watch?v=abc"));
        assert!(!is_url("https://"));
        assert!(!is_url("https://example.com/a song"));
        assert!(!is_url("file:///C:/song.mp3"));
    }

    #[test]
    fn progress_reads_yt_dlp_lines() {
        assert_eq!(
            crate::stems::percent("[download]  45.2% of 3.45MiB at 1.2MiB/s"),
            Some(45.2)
        );
        assert_eq!(
            crate::stems::percent("[download] 100% of 3.45MiB"),
            Some(100.0)
        );
        assert_eq!(crate::stems::percent("[youtube] Extracting URL"), None);
    }

    fn args_of(cmd: &Command) -> Vec<String> {
        cmd.get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn the_audio_command_asks_for_one_song_without_converting() {
        let cmd = command(
            Path::new("yt-dlp.exe"),
            "https://example.com/song",
            Path::new("C:\\Music"),
            false,
            None,
        );
        let args = args_of(&cmd);
        assert!(args.contains(&"--no-playlist".into()));
        assert!(args.contains(&"--playlist-items".into()));
        assert!(args.join(" ").contains("bestaudio[ext=m4a]"));
        assert!(!args.join(" ").contains("--merge-output-format"));
        assert_eq!(
            args.last().map(String::as_str),
            Some("https://example.com/song")
        );
        let dash = args.iter().position(|a| a == "--").unwrap();
        assert_eq!(dash, args.len() - 2, "the URL comes after --");
    }

    #[test]
    fn the_video_command_prefers_h264_and_merges_into_mp4() {
        let cmd = command(
            Path::new("yt-dlp.exe"),
            "https://example.com/song",
            Path::new("C:\\Music"),
            true,
            Some(Path::new("C:\\ffmpeg\\bin\\ffmpeg.exe")),
        );
        let args = args_of(&cmd);
        let line = args.join(" ");
        assert!(line.contains("bv*[vcodec^=avc1][ext=mp4]+ba[acodec^=mp4a]"));
        assert!(line.contains("--merge-output-format mp4"));
        assert!(line.contains("--ffmpeg-location C:\\ffmpeg\\bin"));
        assert!(line.contains("bestaudio[ext=m4a]"), "falls back to audio");
        assert_eq!(
            args.last().map(String::as_str),
            Some("https://example.com/song")
        );
    }

    #[test]
    fn video_without_ffmpeg_is_refused_before_spawning() {
        let mut y = YtDlp {
            exe: Some(PathBuf::from("missing-yt-dlp")),
            url: TextEdit::new("https://example.com/song"),
            ..YtDlp::default()
        };
        y.start(true);
        assert!(!y.busy);
        assert!(
            y.error
                .as_deref()
                .is_some_and(|e| e.contains("ffmpeg")),
            "{:?}",
            y.error
        );
    }

    #[test]
    fn only_song_files_are_counted() {
        let dir = std::env::temp_dir().join(format!("stemruner-ytdlp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["a.m4a", "b.MP3", "c.flac", "d.wav", "e.mp4", "f.MOV"] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        for name in ["g.part", "h.webm", "i.txt"] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        assert_eq!(songs_in(&dir).len(), 6);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_checksum_list_finds_the_windows_binary() {
        let exe = "ac8abef21e2c2a6a341cff7969b05497aad40390b22beb5ab1bd1cdcf8792df5";
        let sums = format!(
            "72dc239eb5d7706361f166198753981d5353ef2d44672d0a5034a57ce595b26d  yt-dlp\n{exe}  yt-dlp.exe\n"
        );
        assert_eq!(parse_sums(&sums, "yt-dlp.exe").as_deref(), Some(exe));
        assert_eq!(
            parse_sums(&format!("{exe} *yt-dlp.exe"), "yt-dlp.exe").as_deref(),
            Some(exe),
            "a leading star marks a binary file"
        );
        assert_eq!(parse_sums("no hashes here", "yt-dlp.exe"), None);
        assert_eq!(parse_sums("not-hex  yt-dlp.exe", "yt-dlp.exe"), None);
        assert_eq!(parse_sums(&sums, "other.exe"), None);
    }

    #[test]
    fn the_managed_copy_lives_under_the_app_folder() {
        let exe = managed_exe();
        assert_eq!(exe.file_name().and_then(|n| n.to_str()), Some("yt-dlp.exe"));
        assert!(exe.starts_with(managed_dir()));
        assert!(managed_dir().ends_with(Path::new("StemRuner").join("bin")));
    }

    #[cfg(windows)]
    #[test]
    fn the_sha256_matches_the_known_hash() {
        let file = std::env::temp_dir().join(format!("stemruner-sha-{}", std::process::id()));
        std::fs::write(&file, b"abc").unwrap();
        let hash = sha256(&file);
        let _ = std::fs::remove_file(&file);
        assert_eq!(
            hash.as_deref().ok(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
            "file {:?}: {:?}",
            file,
            hash
        );
    }

    #[test]
    fn installing_holds_off_the_check_and_the_download() {
        let mut y = YtDlp {
            installing: true,
            url: TextEdit::new("https://example.com/song"),
            ..YtDlp::default()
        };
        y.install();
        y.check();
        y.start(false);
        assert!(!y.finding);
        assert!(!y.busy);
    }

    #[test]
    fn a_cancel_before_spawn_is_not_an_error() {
        let mut y = YtDlp {
            exe: Some(PathBuf::from("missing-yt-dlp")),
            url: TextEdit::new("https://example.com/song"),
            ..YtDlp::default()
        };
        y.start(false);
        assert!(y.busy);
        y.cancel();
        // the fake executable never runs; poll just must not panic
        for _ in 0..100 {
            y.poll();
            if !y.busy {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(!y.busy);
    }
}