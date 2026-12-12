# Changelog

## [Unreleased]

- Theme option: System (follows the desktop's light/dark setting), Light or Dark.
- Softer colours: charcoal and warm-paper backgrounds, plus a choice of muted accents
  (Sage, Ocean, Dusk, Sand) that also colour the on-screen markers.
- Fixed lint errors reported by newer Rust versions in CI.
- Hovering over a monitor in the window marks the real screen with a frame and its number.
- Monitor tooltip with name, resolution and position.
- App icon in the window and taskbar; icons on buttons.
- `install.sh` also works from a source checkout (builds first if needed).
- Security: CI checks, CodeQL scanning, cargo-deny dependency audit, Dependabot,
  OpenSSF Scorecard, CODEOWNERS, signed release provenance and `SHA256SUMS`, `SECURITY.md`.

## [0.1.0] - 2026-12-12

First release.

- Window that detects pen tablets and monitors and draws the monitor layout to scale.
- Map a tablet to one monitor or to all monitors.
- Keep the tablet's aspect ratio (crops the tablet area on Wacom tablets; elsewhere leaves a thin margin of the screen unused).
- "Identify screens" shows a big number on each monitor.
- Remembers your choice and can re-apply it at login.
- Command line: `--list`, `--map`, `--apply-saved`.
- Linux X11 only, for now.
