---
name: rune-framework
description: Work on Rust apps built with the Rune framework (github.com/anomalyco/rune) - reading its API, writing El/Tx views, running headless snapshots, and bumping the pinned dev rev with its [patch.crates-io] block. Use when changing StemRuner or any Rune app, when a Rune type/field changed, or when checking/updating a Rune pin.
---

# Rune framework

Rune is a pre-release, GPU-rendered Rust UI framework (wgpu + winit) for
macOS/Windows/Linux/iOS/web. Apps pin a `dev` commit; `dev` is never rewritten.
No releases, no semver: the rev is the version.

## Read the source at the pinned rev, not the web

Cargo keeps the checkout at the exact rev the app uses:

```
~/.cargo/git/checkouts/rune-c9b805e9ed8a3730/<rev8>/   # rev8 = first 8 chars, e.g. ed22520
```

The folder hash `rune-c9b805e9ed8a3730` is stable while the URL stays
`https://github.com/anomalyco/rune`. If the checkout is missing, run
`cargo check` once or `cargo fetch`.

Use it to grep real signatures instead of guessing:

```powershell
cd <checkout>
rg -n "pub struct FileDialogOptions" crates\rune\src
rg -n "pub fn open_file" crates\rune\src
```

Docs to read there, in order: `crates/rune/README.md`, `examples/README.md`
(+ `examples/hello`), `crates/rune-kit/README.md`, `ARCHITECTURE.md`,
`CHANGELOG.md`. Live component gallery: https://anoma.ly/rune/components/.
Do not edit the cargo checkout; it is shared cache.

## Updating the pin (verified recipe)

1. Find the tip of `dev`:

```powershell
git ls-remote https://github.com/anomalyco/rune refs/heads/dev
```

2. Replace the old rev in **every** line of `Cargo.toml`: the `rune`
   dependency and all `[patch.crates-io]` entries. As of dac9c282 the five
   patches are: `wgpu-hal`, `naga`, `winit`, `sctk-adwaita`, `parley_engine`.
   Rune dropped its four `accesskit_*` patches in dac9c282, so mirror the
   upstream `Cargo.toml` `[patch.crates-io]` block exactly: add and remove
   entries with it, never carry a stale one (a git patch of a crate the repo
   no longer packages breaks resolution).
3. Validate and build:

```powershell
rune check --pins-only --rune-manifest <checkout>\Cargo.toml   # "Rune pins agree"
cargo check --all-targets
cargo test
```

4. Preview breakage before building, and only then decide:

```powershell
git clone --bare --filter=blob:none https://github.com/anomalyco/rune <temp>\rune-upstream
cd <temp>\rune-upstream
git log --oneline <oldrev>..dev
git diff <oldrev>..dev -- crates/rune/src/lib.rs | Select-String '^-'   # removed re-exports
```

A clean `cargo check` is the real test: most breaks are additive public
fields in structs apps build as literals. Upstream keeps this list of literal
structs: `AppSpec`, `Env`, `Elevation`, `PaletteSeed`, `OverlaySpec`,
`TextStyle`, `RunOptions`, `ScrollSpec`, `Span`, `ByteFrame`, `SurfaceDraw`,
`LayerSpec`. Seen so far: `FileDialogOptions` gained `add_to_recent`
(`true`) in dc55e616, then `allow_directories` (`false`) and `filter_label`
(`None`) in ed225203 - set all three in every literal (StemRuner has four).
El handlers were also consolidated: `El::on_press_tx` retired in dac9c282 and
`El::on_press` takes either `|s: &mut S|` or `|s: &mut S, tx: &mut Tx|`.

5. After a code change, `./package.ps1` (see the `stemruner-release` skill).

## Local project: StemRuner

- `rune = { git = ..., features = ["native-file-dialog"] }`; feature
  `hot = ["rune/hot"]`.
- `rune.toml` `[dev]` patches `src/view.rs`, `src/ui/**/*.rs`, bin `stem-runer`.
- `rune dev` on Windows defaults to watch-and-restart (stock `dx` has Windows
  patching bugs); hot mode needs a patched `dx`. The installed `rune` CLI is
  built from an older rev and still works - `rune check` only validates pins.
- Headless check, no audio or files: `cargo run -- --scene demo --snap shot.png`
  (verified: renders the real UI to PNG on the GPU, ~1.3 s init). Rune ignores
  custom CLI flags; use env vars (`STEMRUNER_OPEN`, `STEMRUNER_DECODE`).
  Other tooling flags: `--at <s|mark:NAME±S>`, `--tree out.json`,
  `--tree-at`, `--script script.json`, `--size WxH`, `--scale`, `--theme`,
  `--frames/--fps/--out` (dumps), `--strip`, `--crops`, `--list-scenes`,
  `--window`, `--desktop`, `--video`. In-app frame readback:
  `Tx::capture_frame` and `Tx::capture_frame_rect` (added in dc55e616).
  Delete the PNG afterwards: it is not gitignored.
- Views are `fn view(s: &State, cx: &mut Cx<State>) -> El`; events use
  `on_press_tx` / `on_press`; async results come back as actions.

## Skills ecosystem

`npx skills find rune` returns Svelte runes, the unrelated Rune language, and
Bitcoin runes. The only official Rune(GUI) skill is
`anomalyco/opencode-rune@rune-ui` and it is **not** for framework development:
it teaches writing ```ui fenced outlines for OpenCode (Rune) chat replies.
