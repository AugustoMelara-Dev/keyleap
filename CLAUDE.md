# Working in this repo

A Windows app that lets you click anything from the keyboard. Rust. The brief is `docs/interno/ENCARGO.md` (Spanish); the current state is `docs/interno/ESTADO.md`. Read both before doing anything.

## Central rule
A click lands on the element that showed the label, or it does not land. If the window moved, the element is gone or something covers it, cancel and say so.

## Fixed rules
- Talk to the owner in Spanish. Code, commits, README and issues are in English. The app and the site ship in English and Spanish.
- Commits use the author of the first commit, with no co-author, tool or session lines.
- Commit and push the working branch after each step. Never push to `main`, never force.
- No releases, no publishing, no paid services, no secrets. The repo is public.
- Actions: only `windows-latest`, `ubuntu-latest`, `windows-11-arm`. Third-party actions pinned by hash, permissions at the minimum. Only the orchestrator starts runs.
- Nothing invented: no numbers that were not measured.
- Private screenshots given by the owner never enter the repo.

## Layout
- `crates/core`: pure logic, no Windows, takes the clock as input, also builds to WASM.
- `crates/win`: all Windows code behind traits. The only crate with `unsafe`, each block with a `SAFETY:` comment.
- `crates/app`: the resident process. `crates/settings`: settings and first run.
- `fixtures/`: test apps with known buttons. `site/`: the web page.
- Dependencies point one way: `app` -> `win` -> `core`.
- The product name lives in `crates/core/src/name.rs`.

## Checking
- `scripts/verify` runs level 1 and prints each gate with its time. It must pass before every commit.
- Level 2 runs on real Windows in Actions on push to the working branch.
- A fix comes with a test that failed first. Never weaken a test or a threshold.
- The ten properties in section 5 of the brief are not negotiable.

## Privacy
Never write key presses, typed text or element names from other apps to disk or to a log. The keyboard hook exists only while labels are on screen. No network connections.
