<div align="center">

<img src="assets/icon.png" width="88" alt="StemRuner">

# StemRuner

<sub>Mark a bar, loop it, slow it down without touching the pitch, and practise it until it is yours.</sub>

[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows-0078D4.svg)](#quick-start)

<a href="https://opencode.ai"><picture><source srcset="https://opencode.ai/brand/badges/opencode-built-with-a-dark-20.svg" media="(prefers-color-scheme: dark)"><source srcset="https://opencode.ai/brand/badges/opencode-built-with-a-light-20.svg" media="(prefers-color-scheme: light)"><img src="https://opencode.ai/brand/badges/opencode-built-with-a-light-20.svg" alt="Built with OpenCode" height="20"></picture></a>
<a href="https://github.com/anomalyco/opencode-rune"><img src="https://img.shields.io/badge/engine-Rune-242424?style=flat-square&labelColor=161616" alt="Engine: Rune" height="20"></a>
<img src="https://img.shields.io/badge/backends-Metal%20%C2%B7%20DX12%20%C2%B7%20Vulkan%20%C2%B7%20WebGPU-242424?style=flat-square&labelColor=161616" alt="Backends: Metal, DX12, Vulkan, WebGPU" height="20">

**[Quick Start](#quick-start)** · **[Features](#features)** · **[Stem separation](#stem-separation)** · **[Manual](MANUAL.md)** · **[Design](DESIGN.md)** · **[License](#license)**

</div>

![StemRuner practising a 15-minute song: waveform, two lanes, A-B markers, saved fragments, metronome and speed controls](assets/preview.png)

---

> **A desktop practice player for musicians.** Import a song, drag an A-B span on the waveform, loop it, change the speed with the pitch intact, and save the span as a named *fragment* of that song. When a part is too dense to hear, separate the song into stems and practise one instrument at a time.

Unlike a media player, every control here serves repetition: the loop survives seeks, the speed is global, fragments remember their own speed, and the metronome locks to the song instead of to a clock of its own.

---

## Features

| | Feature | What it does |
| --- | --- | --- |
| 🎧 | **Library** | mp3, flac, wav, m4a and video (mp4, m4v, mov), dragged in or picked from disk. Search, filter by fragments/stems, sort by date or artist. |
| ▶️ | **A-B loop** | Drag to mark, grab either handle to adjust, mark A and B at the playhead, loop on drop while it plays. |
| 🐢 | **Pitch-preserved speed** | 0.25×–2× in 0.05 steps, global across songs, remembered per fragment. |
| ✂️ | **Named fragments** | Drag a span and the name card takes the name right there (default `Fragmento N`, Enter to create). Bands show their name over the tracks: double click one to pick it, click to scrub, drag its ends to reshape it. Picking, editing and saving each say so, and the editing bar types A and B to the exact second. Tags, speed, cut and merge live in the sidebar. |
| 🔍 | **Waveform workbench** | Peaks / RMS / detail rendering, zoom with the wheel, minimap of the whole song, centre-drag panning, 5.1 layout. |
| 🥁 | **Metronome** | Click aligned to the song, 40–240 BPM, 2–7 beats per bar, automatic tempo and time-signature detection, loop gap. |
| 🎛️ | **Stem separation** | Install a portable [audio-separator](https://github.com/nomadkaraoke/python-audio-separator) environment, pick a model, split into 2, 4 or 6 stems, with GPU detection and progress. |
| 🎚️ | **Multitrack mixer** | One lane per stem with its own wave, volume, mute and solo; the engine mixes them live. |
| 🎬 | **Video** | Dock the video over the tracks, detach it into a floating window, minimise or maximise it; it follows every seek and loop. |
| 🌐 | **YouTube** | Paste a URL, download audio or video with yt-dlp (installed and SHA-256 verified from inside the app). |
| 🌗 | **Interface** | System / light / dark theme, OLED black, text size, Spanish and English, every shortcut remappable. |

---

## Quick Start

**[Download StemRuner.msix](https://github.com/BarbarianTarkus/StemRuner/releases/latest/download/StemRuner.msix)** (latest release) and open it. Requires Windows 10 1809 or later.

Windows warns that the publisher is untrusted — accept it and the app installs. To skip the
warning, trust the release certificate once, as administrator, then install:

```powershell
certutil -addstore TrustedPeople StemRuner-dev.cer   # from the latest release
Add-AppxPackage StemRuner.msix
```

Inside the MSIX, `%APPDATA%\StemRuner` is redirected into the package's local store; the
library and settings live at `%LOCALAPPDATA%\Packages\...` from then on.

<details>
<summary><b>Build from source</b></summary>

```sh
git clone https://github.com/BarbarianTarkus/StemRuner.git
cd StemRuner
cargo run
```

Needs Windows and a Rust toolchain with edition 2024 (1.85+). The first build compiles Rune
from the pinned revision, so it takes a while; after that `cargo run` starts in seconds.

</details>

<details>
<summary><b>Build the MSIX installer</b></summary>

`package.ps1` builds the release binary, generates the manifest, updates the tile art from
`assets/icon.svg` and signs `release\StemRuner.msix` with the development certificate.

```powershell
winget install --id microsoft.winappcli   # once, provides the SDK build tools
powershell -ExecutionPolicy Bypass -File package.ps1
winapp cert install devcert.pfx          # once per machine, as administrator
Add-AppxPackage release\StemRuner.msix
```

</details>

<details>
<summary><b>Development</b></summary>

```sh
rune dev                                   # hot reload of src/
cargo test                                 # headless Rune runtime, decoding, voices, metronome
cargo run -- --scene demo --snap shot.png  # synthetic song, no files and no speakers
cargo run -- --scene multi --snap shot.png # multitrack workbench
```

`--script events.json --at 1.0 --tree tree.json` drive the UI before the snapshot and dump
the accessibility tree; that is how the screenshots in this README are made.

</details>

<details>
<summary><b>Environment variables</b></summary>

| Variable | Effect |
| --- | --- |
| `STEMRUNER_OPEN` | Path of a song to open at startup. |
| `STEMRUNER_DECODE` | Decode that file, print sample rate, channels and duration, exit without a window. |
| `STEMRUNER_LANG` | Force `es` or `en` for one run, ignoring the saved language. |

</details>

<details>
<summary><b>Where your data lives</b></summary>

| Path | Contents |
| --- | --- |
| `%APPDATA%\StemRuner\library.json` | Songs and their fragments. |
| `%APPDATA%\StemRuner\settings.json` | Theme, language, shortcuts, download folder, separation setup. |
| `%LOCALAPPDATA%\StemRuner\stems\<song>\<model>\` | Separated stems, as flac. |
| `%LOCALAPPDATA%\StemRuner\bin\yt-dlp.exe` | Portable yt-dlp installed by the app. |

</details>

---

## Stem separation

![The same song split into six stems: vocals, drums, bass, other, guitar and piano, each with its own wave, volume, mute and solo](assets/multitrack.png)

The app does not bundle a Python stack; it builds one next to your data the first time you ask
for it:

1. **Set up the engine** — stem separation screen → install: a portable Python, a venv and
   [`audio-separator`](https://github.com/nomadkaraoke/python-audio-separator) with PyTorch and
   ONNX, inside `%LOCALAPPDATA%\StemRuner`.
2. **Pick a model** — Demucs (2/4/6 stems), MDX23C and BS-Roformer, with an estimate of load
   and time for your hardware.
3. **Separate** — progress and logs stream into the panel; the stems land in the song's folder
   and **Multitrack** switches to one lane per stem.

Hardware is probed before the run (CPU, CUDA, ROCm, DirectML) and the estimate uses the median
pace of previous runs with the same model and device.

---

## Tech Stack

| Layer | Choice | Why |
| --- | --- | --- |
| Language | Rust 2024, `#![forbid(unsafe_code)]` | One binary, no runtime, no GC in the audio path. |
| UI | [Rune](https://github.com/anomalyco/rune) (pinned `dev` rev) | Native GPU UI with a headless renderer for screenshots and tests. |
| Audio out | `cpal` (WASAPI) | Rune only plays audio on Linux/macOS; Windows needs its own stream. |
| Time-stretch | `signalsmith-stretch` | Speed changes that keep the pitch. |
| Decoding | `symphonia` (mp3, flac, wav, mp4/aac) | Pure Rust, no ffmpeg for audio. |
| i18n | `rust-i18n` + `sys-locale` | Embedded `locales/*.json`, language at first run. |
| Storage | `serde_json` | Human-readable library and settings. |
| Downloads | `yt-dlp` | Installed by the app, checked against the official SHA-256. |
| Packaging | MSIX via the winapp CLI | Store-style install, tiles from `assets/icon.svg`. |

```
src/
  main.rs          entry point, scenes, env hooks
  library.rs       songs on disk, fragments, containers
  settings.rs      theme, language, shortcuts, separation setup
  session.rs       what to restore on the next start
  tempo.rs         beat and time-signature detection
  metronome.rs     the click stream
  ytdlp.rs         yt-dlp detection, install, download, ffmpeg
  audio/           decode, stretch, mix, output stream
  stems/           models, catalogue, install, separation, history
  app/state/       one module per concern: songs, transport, zoom, video, mix, metro, fragments
  app/tests/       headless tests
  view/            one module per surface: practice, tracks, sidebar, overview, wave, settings…
locales/           es.json, en.json
assets/            icon and screenshots
```

---

## Contributing

1. Fork the repo and create a branch off `master`.
2. Keep the rules in [AGENTS.md](AGENTS.md): English in code and commits, one logical change
   per commit, a test for every new branch or loop.
3. Run `cargo test` and `cargo run` before pushing; open the PR with what changed and why.

---

## Acknowledgements

StemRuner is mostly glue around other people's work. Thank you:

| Project | Used for |
| --- | --- |
| [Rune](https://github.com/anomalyco/rune) | The native GPU UI, its headless renderer and the window. |
| [audio-separator](https://github.com/nomadkaraoke/python-audio-separator) | The stem separation engine the app installs and drives. |
| [PyTorch](https://pytorch.org) · [ONNX Runtime](https://onnxruntime.ai) | Running the separation models on CPU or GPU. |
| [Demucs](https://github.com/adefossez/demucs) · MDX23C · BS-Roformer | The separation models themselves, packaged by [audio-separator](https://github.com/nomadkaraoke/python-audio-separator). |
| [yt-dlp](https://github.com/yt-dlp/yt-dlp) | Downloading audio and video from a URL. |
| [cpal](https://github.com/RustAudio/cpal) | The WASAPI output stream on Windows. |
| [signalsmith-stretch](https://github.com/Signalsmith-Audio/signalsmith-stretch) | Pitch-preserved speed changes. |
| [symphonia](https://github.com/pdeljanov/Symphonia) | Decoding mp3, flac, wav and m4a. |
| [rust-i18n](https://github.com/longbridge/rust-i18n) · [sys-locale](https://github.com/1Password/sys-locale) | Spanish and English, chosen from the system at first run. |
| [winapp CLI](https://github.com/microsoft/winappcli) | Building and signing the MSIX installer. |

## License

MIT — BarbarianTarkus. See [LICENSE](LICENSE).

<div align="center"><sub>Built with <a href="https://github.com/anomalyco/rune">Rune</a>.</sub></div>