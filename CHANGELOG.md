# Changelog

## [0.1.0] - 2026-12-12

First release.

- Map a pen tablet to one monitor or to all monitors, in one click.
- **Linux** (X11) works directly. **Windows, macOS and Linux Wayland** work through
  OpenTabletDriver (experimental).
- Finds tablets and monitors automatically, and notices when they are plugged in or out.
  Each tablet is shown as a card with its tools and current mapping.
- Three tabs: **Map**, **Screens** (layout, details, Identify screens) and **Settings**.
- Each tablet remembers its own monitor, and can be re-applied at login on all three systems.
- Hover over a monitor to mark the real screen with a frame and its number (Linux X11).
- Keep the tablet's aspect ratio, so circles stay round.
- Light, Dark or System theme, with four soft accent colours.
- Command line: `--list`, `--map`, `--identify`, `--apply-saved`.
- Downloads: Linux `.deb` and `.tar.gz`, Windows `.zip`, macOS universal app, all with
  signed build provenance and `SHA256SUMS`.
