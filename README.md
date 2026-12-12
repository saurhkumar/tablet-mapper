# Tablet Mapper

[![ci](https://github.com/saurhkumar/tablet-mapper/actions/workflows/ci.yml/badge.svg)](https://github.com/saurhkumar/tablet-mapper/actions/workflows/ci.yml)
[![codeql](https://github.com/saurhkumar/tablet-mapper/actions/workflows/codeql.yml/badge.svg)](https://github.com/saurhkumar/tablet-mapper/actions/workflows/codeql.yml)
[![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/saurhkumar/tablet-mapper/badge)](https://scorecard.dev/viewer/?uri=github.com/saurhkumar/tablet-mapper)

**Map your pen tablet to one monitor, or all of them, on Linux.**

With several monitors, a pen tablet normally covers the whole desktop. Your pen
strokes get squashed across two or three screens, and reaching the right monitor is
awkward. Tablet Mapper lets you pick one monitor in a single click, so the tablet
covers only that screen.

![Tablet Mapper window](docs/screenshot.png)

- **One small file.** A single ~6 MB program. You don't need Python, xsetwacom or
  xinput installed.
- **Finds your tablet and monitors** automatically and draws your monitor layout to scale.
- **One monitor or all monitors.** Click the monitor you want, then Apply.
- **No stretching.** "Keep aspect ratio" keeps circles round when the tablet's shape
  differs from the monitor's.
- **See which monitor is which.** Hover over a monitor in the window and the real
  screen gets a coloured frame with its number. **Identify screens** marks all of them at once.
- **Easy on the eyes.** Light, Dark or System theme (follows your desktop), with
  four muted accent colours: Sage, Ocean, Dusk and Sand.
- **Remembers your choice** and can re-apply it each time you log in.
- **Command line too**, for scripts and keyboard shortcuts.

## Supported systems

| System | Status |
|---|---|
| Linux, X11 session (e.g. "Ubuntu on Xorg") | ✅ Supported |
| Linux, Wayland session (default on newer Ubuntu and Fedora) | 🚧 Planned |
| Windows, macOS | 🚧 Planned |

**Tablets:** anything that shows up as an absolute pen device. That covers Wacom,
Huion, XP-Pen, Gaomon and most others. On Wacom tablets, "keep aspect ratio" uses
a slightly smaller area of the tablet. On other brands it leaves a thin strip of
the screen unused instead.

Tested on:

| Tablet | System |
|---|---|
| Wacom One by Wacom M (CTL-672) | Ubuntu 22.04, GNOME on X11 |

Got it working on another tablet? Please open an issue or pull request to add it to this list.

### Am I on X11 or Wayland?

Run this in a terminal:

```sh
echo $XDG_SESSION_TYPE
```

If it prints `wayland` and you use Ubuntu, log out. On the login screen, click the
gear icon ⚙ and choose **"Ubuntu on Xorg"**.

## Install

Download the latest release from the **[Releases page](../../releases)**.

### Option 1: `.deb` package (Ubuntu, Debian, Mint, Pop!_OS)

```sh
sudo apt install ./tablet-mapper_0.1.0_amd64.deb
```

Then open **Tablet Mapper** from your applications menu.

### Option 2: any Linux (no sudo needed)

```sh
tar xzf tablet-mapper-0.1.0-linux-x86_64.tar.gz
cd tablet-mapper-0.1.0-linux-x86_64
./install.sh
```

This installs to `~/.local/bin` and adds a menu entry. To remove it, run `./install.sh --uninstall`.

If you'd rather not install anything, just run the program directly: `./tablet-mapper`.

## Usage

1. Plug in your tablet and open **Tablet Mapper**.
2. Click the monitor you want, or choose **All monitors**.
   Not sure which one is which? Hover over a monitor, and the real screen lights up
   with its number.
3. Click **Apply**.

Tick **"Re-apply my mapping when I log in"** to make the choice stick across reboots.

### Command line

```text
tablet-mapper                      Open the window
tablet-mapper --list               List tablets and monitors
tablet-mapper --map <TARGET>       Map the tablet and remember the choice
      TARGET is `all`, a monitor name (e.g. HDMI-0) or number (e.g. 2)
      --tablet <NAME>              Which tablet (default: the first one)
      --stretch                    Fill the target exactly (may distort shapes)
tablet-mapper --identify           Show each monitor's number on screen
tablet-mapper --apply-saved        Re-apply the remembered mapping
```

Example: switch the pen to monitor 2.

```sh
tablet-mapper --map 2
```

**Tip:** you can give monitors their own keyboard shortcuts. In GNOME, go to
*Settings → Keyboard → Custom Shortcuts* and add a shortcut for
`tablet-mapper --map 1`, another for `tablet-mapper --map 2`, and one for `tablet-mapper --map all`.

## Troubleshooting

**"No pen tablet found"**
Check that the tablet is plugged in, then click **Refresh**. Run `tablet-mapper --list`
to see what was detected. If your tablet is missing, please open an issue and include
the output of `xinput list`.

**The mapping is lost after unplugging the tablet or waking from sleep**
Linux resets the tablet when it reconnects. Click **Apply** again, or run
`tablet-mapper --apply-saved`. Automatic re-apply on reconnect is planned.

**Nothing happens when I click Apply**
You are probably in a Wayland session. See [Am I on X11 or Wayland?](#am-i-on-x11-or-wayland).

**The pen moves on the wrong monitor**
Hover over each monitor in the window to see which real screen lights up, then select that one.

**Where are my settings?**
Settings are saved in `~/.config/tablet-mapper/config.json`. The login entry is at
`~/.config/autostart/tablet-mapper.desktop`.

## How it works

Tablet Mapper talks to the X server directly. It reads the monitor layout from
RandR and finds pen devices through XInput 2. It then sets the pen's standard
*Coordinate Transformation Matrix*, the same setting `xinput map-to-output` changes.
On Wacom tablets it also sets the *Wacom Tablet Area* setting, which is used for
"keep aspect ratio."

## Build from source

You need [Rust](https://rustup.rs) 1.88 or newer.

```sh
git clone <this repository>
cd tablet-mapper
cargo build --release
./target/release/tablet-mapper
```

To build the program and install it for your user in one step, run `./install.sh` from the source folder.

Before opening a pull request, run the same checks CI runs:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo deny check     # needs: cargo install cargo-deny
```

To build the `.deb` package:

```sh
cargo install cargo-deb
cargo build --release
cargo deb --no-build
```

### Project layout

```text
src/
├── main.rs          # command line, starts the window
├── gui.rs           # the window (egui)
├── actions.rs       # operations shared by the window and the command line
├── config.rs        # saved settings and login autostart
├── icon.rs          # the app icon, drawn in code (no image files)
├── mapping.rs       # mapping maths (unit-tested)
├── theme.rs         # light/dark/system theme and accent colours
└── backend/
    ├── mod.rs       # the interface every platform implements
    ├── x11.rs       # Linux X11 support
    └── x11_overlay.rs  # on-screen monitor markers
```

New platforms, such as Wayland, Windows or macOS, go in `src/backend/` and implement
the `Backend` trait in `backend/mod.rs`.

### Releasing

Bump `version` in `Cargo.toml`, update `CHANGELOG.md`, then push a tag:

```sh
git tag v0.1.0
git push origin v0.1.0
```

GitHub Actions then builds the `.tar.gz` and `.deb` files and attaches them to a new release.

## Security

- **Found a security problem?** Please report it privately. See [SECURITY.md](SECURITY.md).
- **Checking a download:** every release file has a signed build attestation and
  a `SHA256SUMS` file. To confirm a file was built by this repository's CI:

  ```sh
  gh attestation verify tablet-mapper-0.1.0-linux-x86_64.tar.gz --repo saurhkumar/tablet-mapper
  ```

- **How changes are checked:** every pull request needs the maintainer's approval
  and must pass several automated checks: tests, lint, CodeQL code scanning, and
  dependency checks for known vulnerabilities, licenses and crate sources.
  Dependabot keeps dependencies up to date.

## Contributing

Issues and pull requests are welcome. The most useful contributions are:

- Reports of tablets that work, or don't. Use the "Tablet works / doesn't work"
  issue form, and include the output of `tablet-mapper --list`.
- Wayland, Windows and macOS support.

Please keep pull requests small and focused. Explain any new dependency, and don't
include binary files or code that downloads things. The pull request checklist
covers the rest.

## License

[MIT](LICENSE)
