---
version: alpha
name: StemRuner
description: Dark-first, waveform-centric design system for a desktop practice player for musicians (A-B loop, pitch-preserved speed, named fragments).
---

## Overview

StemRuner is a desktop practice player for musicians: import a song, mark an A-B span on the
waveform, loop it, change speed without touching pitch, and save the span as a named
*fragment* of that song. The window is a two-pane utility — a song library sidebar on the
left, a waveform workbench on the right — with a keyboard-shortcuts dialog as the only
overlay.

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

Two panes, no page scrolling: a fixed **250 px sidebar** (library) and a fluid **workbench
column**. The workbench stacks top-to-bottom: header (song title + loop chip + timecodes),
the **150 px full-width waveform** (the visual anchor), transport rows, and the fragments
strip. Vertical rhythm uses an 8 px base with half- and three-quarter steps: row gaps of
8, strip gaps of 6, song-list gaps of 3, workbench gaps of 12, main padding of 16,
sidebar padding of 12. The shortcuts dialog is a 430 px centered card over a scrim.

```yaml
spacing:
  xs: 4px
  sm: 8px
  md: 12px
  lg: 16px
  xl: 24px
  sidebar-width: 250px
  waveform-height: 150px
  dialog-width: 430px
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
- **Button and action labels:** verb-first, naming the outcome — "Añadir canciones…",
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
- **Song row** — library list item, 6 px radius, padding 8 × 6, two lines: title (label)
  over "N fragmentos" / "sin fragmentos" (mono-caption). Selected: `primary` at 18%
  alpha; hover: `hover`.
- **Fragment chip** — saved span in the strip: `control-track` fill, 1 px border of the
  fragment's accent at 55% alpha, 4 × 14 px accent bar (2 px radius) beside the name, a
  mono-caption sub-line (status-line), and a "×" chip to delete.
- **Text input** — fragment-name field: `control-track` fill, 8 px radius, padding
  8 × 4, body type, secondary placeholder.
- **Waveform card** — 150 px, 10 px radius, clipped; canvas-drawn content: 1 px peak
  columns in `on-surface-secondary`, 0.5 px center line at 30% alpha, fragment bands at
  16% alpha with a 3 px accent strip, the A-B band (`primary` at 30% alpha, 2 px edges,
  6 × 16 px handles), and a 2 px white playhead. Fragment labels float at the top-left
  of their band when it is ≥ 44 px wide.
- **Dialog** — shortcuts overlay: 55% black scrim, centered 430 px card, 14 px radius,
  `card` fill, 1 px `card-border`, 16 px padding, rows of label + binding chip
  ("Pulsa una tecla…" while capturing), footer right-aligned "Restablecer" + active
  "Cerrar".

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
- Do keep the waveform full-width, uncluttered, and the visual anchor of the window.
- Do follow the OS appearance; never hardcode a mode.
- Don't add drop shadows or gradients — hierarchy is tonal (bg → card) plus hairline
  borders.
- Don't animate state changes; feedback is instant.
- Don't mix languages: the UI copy is Spanish throughout.
- Don't set body text on accent fills: white-on-primary at 12 px is below AA contrast and
  is an accepted trade-off for short chip labels only.
