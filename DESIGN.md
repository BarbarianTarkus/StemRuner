---
version: alpha
name: StemRuner
description: Dark-first, waveform-centric design system for a desktop practice player for musicians (A-B loop, pitch-preserved speed, named fragments).
---

## Overview

StemRuner is a desktop practice player for musicians: import a song, mark an A-B span on the
waveform, loop it, change speed without touching pitch, and save the span as a named
*fragment* of that song. The window is one waveform workbench with a collapsible library
sidebar on the right: the tracks and their waveforms take all the vertical room, while
songs and fragments live in a 300 px panel that folds down to a 44 px rail. The
keyboard-shortcuts dialog is the only overlay besides contextual menus.

The look is **calm, precise, studio-dark**: a near-neutral chrome where the waveform is the
hero, chrome recedes, and color is spent almost entirely on meaning. One interaction accent
(blue) marks active state and the primary action; five further accents exist only as
identity colors for saved fragments. The UI follows the OS light/dark appearance
automatically — dark is the primary mode. It should feel like a well-made audio tool, not a
media streaming app: dense enough for a working screen, quiet enough to stare at for an
hour of practice.


## Colors

The palette is near-neutral chrome plus an oklch accent family tuned per mode (lightness
0.6 in light, 0.66 in dark). Alphas on neutrals are overlays over the surface beneath them,
not solid colors.

- **Primary (Stitch blue, `oklch(0.6 0.17 256)`):** the single interaction color. Active
  chip fill, A-B selection band and handles, loop/metronome-on state, the selected song's
  tint (18% alpha over card), and the primary action ("Guardar fragmento"). White text on
  top.
- **Fragment accents (purple, pink, orange, green, graphite):** identity colors only — each
  saved fragment gets the next one in order, shown as its chip border, color bar, band on
  the waveform, and label. Never used for buttons or chrome.
- **Neutral chrome:** background and card are one step apart tonally; text secondary
  (~50% lightness) carries timecodes, counts, and hints. Control surfaces are translucent
  overlays of the surface color (13–24% in light, 5–8.5% in dark).

```yaml
colors:
  primary: "oklch(0.6 0.17 256)"
  on-primary: "#FFFFFF"
  accent-purple: "oklch(0.6 0.18 300)"
  accent-pink: "oklch(0.62 0.19 357)"
  accent-orange: "oklch(0.68 0.16 58)"
  accent-green: "oklch(0.64 0.16 152)"
  accent-graphite: "oklch(0.58 0.012 265)"
  light:
    bg: "oklch(0.958 0.004 265)"
    card: "oklch(1 0 0)"
    card-border: "oklch(0 0 0 / 0.1)"
    on-surface: "oklch(0.225 0.006 265)"
    on-surface-secondary: "oklch(0.5 0.01 265)"
    separator: "oklch(0.2 0.01 265 / 0.13)"
    control-track: "oklch(0.2 0.01 265 / 0.13)"
    control-off: "oklch(0.2 0.01 265 / 0.24)"
    hover: "oklch(0.2 0.01 265 / 0.07)"
    press: "oklch(0.2 0.01 265 / 0.12)"
  dark:
    primary: "oklch(0.66 0.17 256)"
    accent-purple: "oklch(0.66 0.18 300)"
    accent-pink: "oklch(0.68 0.19 357)"
    accent-orange: "oklch(0.74 0.16 58)"
    accent-green: "oklch(0.7 0.16 152)"
    accent-graphite: "oklch(0.64 0.012 265)"
    bg: "oklch(0.185 0.004 265)"
    card: "oklch(0.232 0.005 265)"
    card-border: "oklch(1 0 0 / 0.05)"
    on-surface: "oklch(0.955 0.003 265)"
    on-surface-secondary: "oklch(0.72 0.008 265)"
    separator: "oklch(1 0 0 / 0.055)"
    control-track: "oklch(1 0 0 / 0.05)"
    control-off: "oklch(1 0 0 / 0.085)"
    hover: "oklch(1 0 0 / 0.016)"
    press: "oklch(1 0 0 / 0.03)"
```

In dark mode swap every `.light.` reference for its `.dark.` twin (including
`colors.primary` → `colors.dark.primary` and the five fragment accents).

## Typography

One family: the platform UI sans (Rune's default sans slot — Segoe UI on Windows, the
system UI font elsewhere). Five small, tightly-spaced levels, all with 1.25 line height and
default letter spacing. Type is quiet: nothing above 13 px, weight carries the hierarchy.

- **Title:** song name and dialog headings.
- **Section:** small group headings over lists ("Canciones", "Fragmentos"), in
  on-surface-secondary.
- **Label:** every button/chip label, song title, status line.
- **Body:** input text and empty-state copy.
- **Mono-caption:** every numeric readout — timecodes, selection, fragment details, BPM,
  hints in the dialog. (Named "mono" in code; currently renders in the sans family. Keep
  using it for all numeric captions regardless.)

```yaml
typography:
  title:
    fontFamily: "System UI Sans"
    fontSize: 13px
    fontWeight: 600
    lineHeight: 1.25
  section:
    fontFamily: "System UI Sans"
    fontSize: 11.5px
    fontWeight: 600
    lineHeight: 1.25
  label:
    fontFamily: "System UI Sans"
    fontSize: 12px
    fontWeight: 500
    lineHeight: 1.25
  body:
    fontFamily: "System UI Sans"
    fontSize: 13px
    fontWeight: 400
    lineHeight: 1.25
  mono-caption:
    fontFamily: "System UI Sans"
    fontSize: 12px
    fontWeight: 500
    lineHeight: 1.25
```

## Layout

One workbench column plus a collapsible **280 px sidebar** on the right (a 44 px rail when
folded). The workbench stacks top-to-bottom: the track header (title, loop badge,
Normal/Multitrack switch, stemming action), the **track card** that grows to fill the
window, and the practice dock (metronome and speed in one row). The track card is one tonal panel: an overview row (channel
layout switch or lane reset, fragment legend, zoom, navigation strip, timestamp ruler),
then the lane rows (one waveform per file channel in Normal, one per stem in Multitrack),
then the transport bar. Vertical rhythm uses an 8 px base with half- and three-quarter
steps: row gaps of 8, list gaps of 3, workbench gaps of 10, main padding of 12, sidebar
padding of 12. The settings dialog is a 780 × 610 px card over a 70% scrim: a 48 px header,
a 186 px tab rail on the left, a scrolling body of captioned cards, and a 56 px footer.

```yaml
spacing:
  xs: 4px
  sm: 8px
  md: 12px
  lg: 16px
  xl: 24px
  sidebar-width: 280px
  sidebar-rail: 44px
  lane-height: 56px
  dialog-width: 780px
  dialog-height: 610px
  dialog-nav: 186px
```

## Elevation & Depth

Flat and tonal. Depth is one step: card on background (plus a hairline
`card-border` in the dialog). No drop shadows on cards, no gradients. The only
"elevated" thing is the modal scrim — 55% black over everything — and even that is a
flat veil, not a shadow. Convey hierarchy with tone, border, and color, never with blur.

## Shapes

Soft-rectangular: a 6–14 px radius family. Chips and inputs take the 8 px middle; list
rows and floating wave-labels take 6; the dialog takes 14; the waveform card sits between
at 10. Micro radii: A-B handles 3 px, fragment color bars 2 px, fragment bands' bottom
strip 1.5 px.

```yaml
rounded:
  xs: 3px
  sm: 6px
  md: 8px
  lg: 12px
  xl: 14px
```

## Motion & Micro-interaction

There is, deliberately, none. Hover, press, selection, and playback state all snap
instantly — a tool you trust shouldn't animate its answers. The only thing that moves is
the canvas-drawn playhead, redrawn each frame straight from the audio clock (never eased,
never lagged), and the waveform repaint when zooming or panning. Reduced-motion needs no
special handling: there is nothing to reduce.

## Voice & Content Strategy

- **Tone of voice:** calm, practical, workshop Spanish. Short phrases that name the
  action; no exclamation marks, no marketing tone.
- **Capitalization:** sentence case everywhere, including headings and buttons.
- **Terminology:** *canción* (never "pista" or "tema"), *fragmento* (the saved span —
  never "loop", "marca", or "clip"; the loop is *bucle A-B*), *onda* (the waveform),
  *atajo* (shortcut), *Metrónomo*, *BPM*. Pick one word per concept and keep it.
- **Button and action labels:** verb-first, naming the outcome — "Elegir canción o vídeo…",
  "Guardar fragmento", "Restablecer", "Cerrar". The play button is a state label, not a
  verb object: "Reproducir" / "Pausa".
- **Empty, loading, and error states:** empty states explain what belongs there and give
  the direct next action ("Todavía no hay canciones" + "Añade un mp3, flac o wav para
  practicar por fragmentos." + an accent CTA chip; "Aún no hay fragmentos: marca A-B en
  la onda y guarda uno."). Errors surface as one quiet status line at the bottom of the
  workbench, in on-surface-secondary, never a modal.
- **Numbers, dates, and units:** timecodes `m:ss.s` (`1:05.3`); speeds and zoom as
  `N.NN×` / `N.N×`; tempo `120 BPM`; meter `3/4`; fragment detail
  `0:12.3 – 0:25.0 · 12.7 s · 0.75×` (en dashes, `·` separators, space before units).

## Components

All controls are one shape: the **chip** — a small label-styled button, padding 10 px
horizontal × 6 px vertical. Everything else is a list row, an input, the waveform canvas,
or the dialog. Component tokens are light-mode by default; the core surfaces carry
explicit `-dark` variants, and anything else swaps `.light.` → `.dark.` per Colors.

- **Chip** — the universal button. Default: `control-track` fill, `on-surface` label
  text, 8 px radius; hover `control-off`. Active (state on, or the primary action):
  `primary` fill with white label. Disabled: default fill, no hover, dimmed. Symbol
  variants ("−", "+", "×", "⏮") stay narrow; value chips in a stepper group
  ("1.00×", "120 BPM") are click-to-reset.
- **Sidebar** — right panel with *Canciones* / *Fragmentos* tabs (counts in the label) and
  a fold control; folded it becomes a 44 px rail with the same two tabs. Songs tab: add
  button, search, filter chips (`Todas`, `Con frag.`, `Con stems`, `Sin stems`) and dense song rows with a selection tick and a
  "⋮" menu. Fragments tab: compact save form (name, tags, selection), search, tag chips,
  and dense fragment rows. Selecting rows swaps in a bulk bar ("N seleccionados" + clear +
  the allowed actions); the ⋮ key or a right click opens the row menu. Naming a fragment
  needs no trip here: drag on the wave and the name card takes the keystrokes.
- **Fragment row** — sidebar list item, 6 px radius, padding 8 × 6: tick, 3 px accent bar,
  name with tag badges over a mono-caption detail line
  (`0:12.3 – 0:25.0 · 12.7 s · 0.75×`), play and "⋮" icons. Hover: `hover`.
- **Lane row** — grows to fill the card, 56 px minimum: a 210 px control strip (color dot, lane name, status, volume
  slider, M and S toggles) beside the lane's waveform canvas. Normal lanes are the file's
  real channels (L/R, or six for 5.1); Multitrack lanes are the separated stems.
- **Text input** - fragment-name and tag fields: `control-track` fill, 8 px radius,
  padding 8 × 4, body type, secondary placeholder.
- **Fragment strip** - a 21 px row over the lanes, under the "FRAGMENTOS" gutter caption and
  held at the top while the lanes scroll: one chip per fragment on the same time axis as the
  waves, in its accent color, the name truncated (a 5 px dot alone when the band is under
  46 px). The picked fragment's chip brightens, widens to 168 px and carries ▶ / ✎ / ⋯
  (play, rename in place, the fragment menu); a second click on it turns it into a field.
  Double-press its name to rename; a fresh selection shows a dashed "borrador" chip with the
  text being typed.
- **Fragment band** - inside each lane's canvas the band (16% accent fill, 3 px bottom strip)
  takes the pointer (`Cursor::Pointer`): a click scrubs to that point, a double press picks
  the fragment (A-B = its span, the cursor back where the click run started, no loop change),
  and its ends answer `Cursor::ResizeEw` and drag that end (8 px grips, first lane left to
  the A-B handles, a fragment on the bench keeps its ends).
- **Editing banner** - a full-width bar between the overview and the fragment strip while a
  fragment is on the bench: "✎ Editando «nombre»", the A and B seconds as small `card` chips
  ("12.00 s") that turn into a `deep` field on press (type, Enter applies, Esc drops), the
  span in seconds, and the filled "Actualizar" beside an ✕. `primary` at 10% fill.
- **Notice** - one line under the header, right-aligned, `card` fill with a `primary` at 45%
  border and a teal dot: "Fragmento «riff» seleccionado · 0:12.0–0:25.0", "Editando «riff».",
  "«riff» guardado.". It takes no presses and goes by itself after 3 s.
- **Name card** - 240 × 26 px, `card` fill, `primary` border, 7 px radius, sitting on the
  selection in the first lane: a name field prefilled with `Fragmento N` (first free number),
  a filled ✓ and an ✕. It opens on a drag or on marking B, takes the keyboard, creates with
  Enter or ✓, and closes on Esc or ✕.
- **Track card** — 10 px radius, clipped; overview row above the lanes with the channel
  layout switch, the waveform view switch (`Picos` / `RMS` / `Detalle`, under the "ONDA"
  label), fragment legend, zoom stepper, a 20 px navigation strip (click/drag to
  scroll the view), and the timestamp ruler. Each lane canvas draws 1 px columns from the
  cached min/max/RMS buckets (exact samples when a column is under one bucket), in the lane
  color, scaled by the song peak, inside a 0.5 px center line at 30% alpha; fragment bands
  at 16% alpha with a 3 px accent strip, the A-B band (`primary` at 30% alpha, 2 px edges,
  6 × 16 px handles on the first lane), and a 2 px white playhead. The three views are
  `Detalle` (default: true asymmetric min/max envelope), `RMS` (peak halo at 30% alpha with
  a solid RMS core) and `Picos` (mirrored absolute peaks, single flat column). Above the
  lanes, the fragment strip names them over the same time axis.
- **Dialog** — settings overlay: 70% black scrim, centered 780 × 610 px card, 12 px
  radius, `bg` fill, 1 px bright border. The 48 px header pairs a gear with "Ajustes"
  and a close icon; the 186 px rail lists icon + label tabs, the active one tinted
  `primary` at 15% with a 40% border. The scrolling body holds captioned cards: a
  10.5 px uppercase tracking caption over a `card` panel whose rows (12 px label, 11.5 px
  hint, right control) are split by 1 px hairlines. Controls are pill groups on a
  `deep` bezel, keycap buttons, a blue switch, and bordered `card` buttons. The 56 px
  footer right-aligns "Restablecer" (shortcuts only) and the filled "Cerrar".

```yaml
components:
  chip-active:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.on-primary}"
    typography: "{typography.label}"
    rounded: "{rounded.md}"
  chip-default:
    backgroundColor: "{colors.light.control-track}"
    textColor: "{colors.light.on-surface}"
    typography: "{typography.label}"
    rounded: "{rounded.md}"
  chip-default-hover:
    backgroundColor: "{colors.light.control-off}"
  song-row:
    backgroundColor: "{colors.light.card}"
    textColor: "{colors.light.on-surface}"
    typography: "{typography.label}"
    rounded: "{rounded.sm}"
  song-row-selected:
    backgroundColor: "oklch(0.6 0.17 256 / 0.18)"
  song-row-hover:
    backgroundColor: "{colors.light.hover}"
  text-input:
    backgroundColor: "{colors.light.control-track}"
    textColor: "{colors.light.on-surface}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
  waveform-card:
    backgroundColor: "{colors.light.card}"
    rounded: "10px"
  dialog-scrim:
    backgroundColor: "rgba(0, 0, 0, 0.55)"
  dialog-card:
    backgroundColor: "{colors.light.card}"
    textColor: "{colors.light.on-surface}"
    typography: "{typography.title}"
    rounded: "{rounded.xl}"
  status-line:
    textColor: "{colors.light.on-surface-secondary}"
    typography: "{typography.mono-caption}"
  window:
    backgroundColor: "{colors.light.bg}"
  chip-active-dark:
    backgroundColor: "{colors.dark.primary}"
    textColor: "{colors.on-primary}"
    typography: "{typography.label}"
    rounded: "{rounded.md}"
  chip-default-dark:
    backgroundColor: "{colors.dark.control-track}"
    textColor: "{colors.dark.on-surface}"
    typography: "{typography.label}"
    rounded: "{rounded.md}"
  chip-default-hover-dark:
    backgroundColor: "{colors.dark.control-off}"
  song-row-dark:
    backgroundColor: "{colors.dark.card}"
    textColor: "{colors.dark.on-surface}"
    typography: "{typography.label}"
    rounded: "{rounded.sm}"
  song-row-selected-dark:
    backgroundColor: "oklch(0.66 0.17 256 / 0.18)"
  song-row-hover-dark:
    backgroundColor: "{colors.dark.hover}"
  waveform-card-dark:
    backgroundColor: "{colors.dark.card}"
    rounded: "10px"
  dialog-card-dark:
    backgroundColor: "{colors.dark.card}"
    textColor: "{colors.dark.on-surface}"
    typography: "{typography.title}"
    rounded: "{rounded.xl}"
  status-line-dark:
    textColor: "{colors.dark.on-surface-secondary}"
    typography: "{typography.mono-caption}"
  window-dark:
    backgroundColor: "{colors.dark.bg}"
```

## Do's and Don'ts

- Do keep exactly one interaction accent per screen; fragment accents are identity, never
  chrome.
- Do put every numeric readout in mono-caption with the formats above.
- Do keep the tracks and their waveforms full-width and uncluttered — they are the visual
  anchor of the window.
- Do follow the OS appearance; never hardcode a mode.
- Don't add drop shadows or gradients — hierarchy is tonal (bg → card) plus hairline
  borders.
- Don't animate state changes; feedback is instant.
- Don't mix languages: the UI copy is Spanish throughout.
- Don't set body text on accent fills: white-on-primary at 12 px is below AA contrast and
  is an accepted trade-off for short chip labels only.
