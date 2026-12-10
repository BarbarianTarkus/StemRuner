# StemRuner

Music practice app in Rust + Rune (pinned fork). No new dependencies unless
explicitly requested. The crate is `#![forbid(unsafe_code)]`.

## Language
- Default to English for everything but the product's own UI text.
- Write code, identifiers, comments, doc comments, test names, README/docs and
  commit messages in English.
- User-facing UI strings follow the product's language; translate them only
  when asked.

## Writing code
- When entering unfamiliar ground (new API, new domain), look up current best
  practices on the web before writing; otherwise follow the style of the
  surrounding code.
- Make the smallest change that fully works, including callers, tests and
  fixtures it breaks.
- Every new non-trivial flow (branch, loop, parser, money/security logic)
  ships with a test.
- A feature is done only when `cargo test` is green and `cargo build` is clean.

## Headless screenshots
Rune renders a window to a PNG natively, with no display and no extra tools, from
the debug build (release builds omit the tooling):
- `target\debug\stem-runer.exe --scene demo --size 1040x700 --snap out.png`
  writes the rendered frame (2x pixels, so 1040x700 becomes 2080x1400).
- `--script events.json` drives the state before the snap, e.g.
  `[{"t":0.2,"type":"key","name":"k","ctrl":true},{"t":0.5,"type":"tap","key":"settings-tab-keys"}]`
  opens Settings and switches tab; `--at 1.0` picks the captured moment.
- `--tree out.json` writes the accessibility element tree (keys, roles, rects)
  for debugging layout and hit targets.
Use this to check UI changes visually before finishing.

## File size
- 150–300 lines: ideal for components, hooks, scoped services or utilities.
  Do not split further if the code loses cohesion.
- 300–500 lines: the usual sweet spot, a module with one clear responsibility.
- 500–1000: acceptable only if it holds a single cohesive responsibility;
  look for natural split points (types, logic, views, utilities).
- Over 1000: split it by responsibility unless it is generated code,
  migrations, fixtures or a lockfile. Agents read large files in chunks,
  spend more tokens and lose track of helpers far from the edit.
- Prioritise large files with high churn, not every long file.
- Test: if you cannot describe what the file does in one sentence without
  joining unrelated tasks with "and", split it.

## Commits
- Atomic commits: one logical change per commit, describable in one sentence
  without "and".
- Only commit a working state: tests pass, the app builds and runs.
- Messages in English, short and imperative.
- BEFORE any commit/reset/rebase: run `git status` and `git log` — multiple
  agent sessions work on this repo in parallel. Never reset a HEAD you did
  not create.

## Finishing a task
- When a completed task changed project code: commit it, then run `./package.ps1`
  to regenerate release\StemRuner.msix (signed installer; the script bumps the
  version itself). Report the new version in your final message.
- Documentation and text-only changes (e.g. .md files) are committed but do not
  need packaging.
