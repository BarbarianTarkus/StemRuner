# StemRuner

Music practice app in Rust + Rune (pinned fork). No new dependencies unless
explicitly requested. The crate is `#![forbid(unsafe_code)]`.

## Writing code
- When entering unfamiliar ground (new API, new domain), look up current best
  practices on the web before writing; otherwise follow the style of the
  surrounding code.
- Make the smallest change that fully works, including callers, tests and
  fixtures it breaks.
- Every new non-trivial flow (branch, loop, parser, money/security logic)
  ships with a test.
- A feature is done only when `cargo test` is green and `cargo build` is clean.

## Commits
- Atomic commits: one logical change per commit, describable in one sentence
  without "and".
- Only commit a working state: tests pass, the app builds and runs.
- Messages in Spanish, no accents, short and imperative.
- BEFORE any commit/reset/rebase: run `git status` and `git log` — multiple
  agent sessions work on this repo in parallel. Never reset a HEAD you did
  not create.

## Finishing a task
- When a completed task changed project code: commit it, then run `./package.ps1`
  to regenerate release\StemRuner.msix (signed installer; the script bumps the
  version itself). Report the new version in your final message.
- Documentation and text-only changes (e.g. .md files) are committed but do not
  need packaging.
