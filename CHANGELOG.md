# Changelog

## [Unreleased]

- **New layout with three tabs**: Map, Screens (layout, details, identify) and Settings
  (appearance, startup, driver, about). The Apply bar stays at the bottom of the Map tab.
- **Each tablet remembers its own monitor.** "Re-apply at login" and `--apply-saved`
  restore every connected tablet. Older config files still load.
- Left and right arrow keys move between monitors on the Map tab.
- **Windows and macOS support (experimental)**, through OpenTabletDriver. The same
  route also works on Linux Wayland. Releases now include a Windows `.zip` and a
  universal macOS `Tablet Mapper.app` with its icon.
- "Re-apply at login" on Windows (registry Run entry) and macOS (LaunchAgent).
- Discovered tablets are shown as cards with their tools and current mapping;
  click one to configure it. Plugging tablets or monitors in or out is detected
  automatically.
- "Apply will map <tablet> ➡ <monitor>" summary, marked "(already active)" when nothing would change.
- New app icon.
- Upgraded the GUI library to egui/eframe 0.38 (needs Rust 1.95+).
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
