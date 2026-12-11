# StemRuner manual

Everything the window can do, screen by screen. For the short version see [README.md](README.md).

## Library

- **Browse file, song or video…** picks one or more `mp3`, `flac`, `wav`, `m4a` files or a `mp4`/`m4v`/`mov`
  video. Each row shows the artist folder, the duration, how many fragments the song has and
  when it was added.
- **Drag files** from Explorer anywhere onto the window: it lights up, the files are added and
  the last one opens.
- **Search or filter…** matches title or artist. The chips sort and filter: **All**, **With
  frags**, **With stems**, **No stems**, **Artist** (by folder) and **Date** (newest first).
- The **⋯** menu on a row removes it from the library; the file stays on disk.

## YouTube

Paste a song or video URL in the download panel to fetch it without leaving the app.

- It uses the `yt-dlp` on your `PATH` or, if there is none, the portable copy in
  `%LOCALAPPDATA%\StemRuner\bin`.
- **Settings → YT-DLP** checks what is available, or offers **Install yt-dlp**: it downloads
  the official `yt-dlp.exe` of the latest release, verifies its SHA-256 against the published
  list and uses it without touching the `PATH` or the rest of the system.
- **Audio only** (m4a, mp3 or flac — no re-encoding, no ffmpeg) or **Video MP4**
  (video + audio, needs **ffmpeg** on the `PATH`). The choice is remembered.
- Files land in `Downloads\StemRuner` (changeable in that tab) and are added to the library when
  the download finishes. One URL per download.
- Video prefers H.264/AAC up to 1080p. A URL that only offers AV1/VP9 may not paint without the
  Windows codec; if no video is available, only the audio is downloaded.

## Video

If the song carries pictures, the **Video** button in the header docks a 16:9 panel over the
tracks; drag the handle under it to change its height.

- Hovering shows **Detach**, which moves it to a floating window, and **×** to hide it.
- The floating window moves by its bar, resizes from the corner, **minimises** to the bar and
  **maximises** over the workbench; **Dock** puts it back.
- The video follows the audio: play, pause, seek, speed and the A-B loop.

## Waveform and A-B

- Drag over the wave to mark A-B; a short click moves the playhead. Grab either end afterwards
  (the top and bottom handles, cursor turns to ↔) to move A or B alone, or place each point with
  the **A** and **B** buttons in the transport at the exact playhead position. Both points are
  kept; if the new one lands before the other they swap.
- **Overview**, above the wave: a minimap of the whole song with the fragments in their colour
  and the visible window. Drag it to move, use `−`, the zoom number and `+` to zoom (clicking the
  number fits the whole song).
- **Wheel** pans, **Ctrl+wheel** zooms at the pointer (also `Ctrl+ +` and `Ctrl+ −`),
  **Shift+wheel** or the side wheel pans horizontally, and **dragging with the middle button**
  moves the song under the view like a map. Clicking a fragment on the wave zooms to its span.
- A-B can be marked **while it plays**: on release the loop moves to the new span and playback
  carries on without a break.

## Transport

`⏮` jumps to the start of the span, `-5s` / `+5s` skip five seconds, the blue button plays or
pauses. **A-B loop** repeats the span.

| Key | Action |
| --- | --- |
| `Space` | Play / pause |
| `←` / `→` | Move 2 s |
| `Esc` | Clear A-B |
| `Ctrl+K` | Settings and shortcuts |

Every shortcut is remappable, see [Settings](#settings).

## Speed

The chips 0.25 / 0.50 / 0.75 / 0.90 / 1.00 / 1.25× are shortcuts; `−` and `+` move in 0.05
steps and **Reset 1.00×** returns to the original. Pitch is preserved. Speed is global:
changing song or opening a fragment does not touch it.

## Fragments

- **Save fragment** adds the current span to the fragment strip with the tags you type,
  separated by commas (`intro, solo`).
- `▶` loads and plays a fragment, `✎` brings it into the selection with its name, tags and speed
  so you can adjust A-B and press **Update fragment**, `✂` **cuts** it at the playhead (the two
  halves become *part 1* and *part 2*; cutting a half again continues with *part 3*…), and `×`
  deletes it.
- **Cut** in the transport does the same with the fragment under the playhead.
- **Merged loop**: tick several fragments and press **Merged loop (N)**; the selection then runs
  from the start of the first to the end of the last and loops.
- The **Fragments** header chips filter by tag (**All** clears the filter).

## Metronome

- The click sounds while you play, aligned to the next beat of the song.
- **Loop gap**: `− N s +` leaves that silence between passes of the A-B loop (0 s by default).
  It is saved with the shortcuts.
- `−` / `+` change the tempo (40–240 BPM, clicking the number returns to 120). The **Auto** chip
  shows the detected tempo and bar pattern and applies them; the beat button cycles 2, 3, 4, 5,
  6 and 7 beats per bar. A bar chosen by hand is respected until you change song, and the first
  beat of every bar is higher-pitched.

## Multitrack

Once a song has stems, **Multitrack** switches from the plain mix to one lane per stem.

- Each lane has its own waveform, volume slider, **M** (mute) and **S** (solo).
- **Clear S/M** returns every lane to audible, full volume.
- The plain mix is the clock at zero level: the stem gains are applied on top of it.
- Stems decode in the background; lanes appear as they are read, and the plain mix plays until
  then.

## Stem separation

**Separate stems…** opens the separation screen.

1. **Install the environment** (first time): a portable Python, a venv and `audio-separator`
   with PyTorch and ONNX, under the folder you choose. Nothing is installed system-wide.
2. **Pick a model**: Demucs 2/4/6 stems, MDX23C, BS-Roformer. The panel shows the size, the
   hardware it found (CPU, CUDA, ROCm, DirectML) and an estimate from previous runs.
3. **Start separation**: progress and the tool log stream in. When the tracks are written they
   land in the song's stems folder and the multitrack refreshes by itself.

You can close the panel and keep practising; separation continues in the background.

## Settings

`Ctrl+K`, or **Settings…** at the bottom of the sidebar. One tab per subject:

- **Interface** — theme (**System**, **Light**, **Dark**), a palette (**StemRuner**, **Dracula**,
  **One Dark**, **Nord**, **Solarized**, **Gruvbox**, **Catppuccin**, **Tokyo Night**), **OLED
  mode** (pure black surfaces in the dark theme), text size, the interface font picked from the
  ones installed on the system, and language (**System**, **Spanish**, **English**) with no
  restart.
- **Colors** — every colour of the palette, by hand, as a hex value (`#rrggbb`, or `#rrggbbaa`
  when it has alpha). An empty field follows the palette; **Reset colors** drops every change.
- **Shortcuts** — click a shortcut, then the new key. `Esc` cancels, and shortcuts do not fire
  while you type in a text field.
- **YT-DLP** — detection, install, download folder, link to the yt-dlp repository.

## Files and environment

| Path | Contents |
| --- | --- |
| `%APPDATA%\StemRuner\library.json` | Songs and fragments. |
| `%APPDATA%\StemRuner\settings.json` | Shortcuts, interface, language, download folder, the rest. |
| `%LOCALAPPDATA%\StemRuner\stems\` | Separated stems. |
| `%LOCALAPPDATA%\StemRuner\bin\` | Portable yt-dlp. |

| Variable | Effect |
| --- | --- |
| `STEMRUNER_OPEN` | Open that song at startup. |
| `STEMRUNER_DECODE` | Decode that file and report, without a window. |
| `STEMRUNER_LANG` | Force `es` or `en` for one run. |

## Development notes

- Rune is pinned to `dev` revision `dac9c282dd97`. Update `rune` and every `[patch.crates-io]`
  entry together, then run `rune check --pins-only`.
- Rune renders a window to a PNG with no display: `target\debug\stem-runer.exe --scene demo
  --size 1280x800 --snap out.png`, plus `--script events.json`, `--at 1.0` and `--tree out.json`.
- Tests must never touch the real data folders: use temp dirs and `State` without a path.