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
pub const SONG_EXTENSIONS: [&str; 4] = ["m4a", "mp3", "flac", "wav"];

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
    pub finding: bool,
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

pub(crate) enum Msg {
    Found(Option<(PathBuf, String)>),
    Progress(f32, String),
    Done(Vec<PathBuf>),
    Fail(String),
}

impl Default for YtDlp {
    fn default() -> Self {
        Self {
            exe: None,
            version: None,
            finding: false,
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
    /// Looks for yt-dlp in PATH off the UI thread; the answer arrives in `poll`.
    pub fn check(&mut self) {
        if self.busy || self.finding {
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

    /// Starts the download of the URL in the panel.
    pub fn start(&mut self) {
        let url = self.url.text.trim().to_string();
        if self.busy || self.finding {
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
        std::thread::spawn(move || download_worker(exe, url, dir, tx, cancel));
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
                Ok(Msg::Found(found)) => {
                    self.finding = false;
                    self.exe = found.as_ref().map(|(exe, _)| exe.clone());
                    self.version = found.map(|(_, version)| version);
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
                    dirty = true;
                    break;
                }
            }
        }
        if self.busy || self.finding {
            self.rx = Some(rx);
        }
        dirty
    }
}

/// Runs `yt-dlp --version` and resolves the executable in PATH.
fn find() -> Option<(PathBuf, String)> {
    let mut version = Command::new("yt-dlp");
    version.arg("--version");
    let out = hidden(&mut version).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let version = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())?
        .to_string();
    let exe = where_exe().unwrap_or_else(|| PathBuf::from("yt-dlp"));
    Some((exe, version))
}

/// The path `where.exe` reports for yt-dlp, for the settings to show.
fn where_exe() -> Option<PathBuf> {
    let mut cmd = Command::new("where.exe");
    cmd.arg("yt-dlp");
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

/// The download command: the best audio the player can decode, no conversion.
fn command(exe: &Path, url: &str, dir: &Path) -> Command {
    let mut cmd = Command::new(exe);
    // shortcut: audio only, so no ffmpeg is needed. Video (bv*+ba/b plus
    // --merge-output-format mp4) needs ffmpeg to merge the streams.
    cmd.arg("--no-playlist")
        .arg("--playlist-items")
        .arg("1")
        .arg("--newline")
        .arg("--no-mtime")
        .arg("-f")
        .arg("bestaudio[ext=m4a]/bestaudio[ext=mp3]/bestaudio[ext=flac]")
        .arg("-P")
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
    tx: Sender<Msg>,
    cancel: Arc<AtomicBool>,
) {
    let before: HashSet<PathBuf> = songs_in(&dir).into_iter().collect();
    let _ = tx.send(Msg::Progress(
        0.0,
        t!("Obteniendo información…").to_string(),
    ));
    let mut cmd = command(&exe, &url, &dir);
    let result = run(&mut cmd, &cancel, |line| {
        if let Some(pct) = crate::stems::percent(line) {
            let _ = tx.send(Msg::Progress(pct / 100.0, t!("Descargando…").to_string()));
        } else if line.starts_with("[ExtractAudio]") || line.starts_with("[Merger]") {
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

    #[test]
    fn the_command_asks_for_one_song_without_converting() {
        let cmd = command(
            Path::new("yt-dlp.exe"),
            "https://example.com/song",
            Path::new("C:\\Music"),
        );
        let args: Vec<String> = cmd
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(args.contains(&"--no-playlist".into()));
        assert!(args.contains(&"--playlist-items".into()));
        assert!(args.join(" ").contains("bestaudio[ext=m4a]"));
        assert!(!args.join(" ").contains("--extract-audio"));
        assert_eq!(
            args.last().map(String::as_str),
            Some("https://example.com/song")
        );
        let dash = args.iter().position(|a| a == "--").unwrap();
        assert_eq!(dash, args.len() - 2, "the URL comes after --");
    }

    #[test]
    fn only_song_files_are_counted() {
        let dir = std::env::temp_dir().join(format!("stemruner-ytdlp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["a.m4a", "b.MP3", "c.flac", "d.wav"] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        for name in ["e.part", "f.webm", "g.txt"] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        assert_eq!(songs_in(&dir).len(), 4);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_cancel_before_spawn_is_not_an_error() {
        let mut y = YtDlp {
            exe: Some(PathBuf::from("missing-yt-dlp")),
            url: TextEdit::new("https://example.com/song"),
            ..YtDlp::default()
        };
        y.start();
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