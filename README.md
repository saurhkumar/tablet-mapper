# Tablet Mapper

[![ci](https://github.com/saurhkumar/tablet-mapper/actions/workflows/ci.yml/badge.svg)](https://github.com/saurhkumar/tablet-mapper/actions/workflows/ci.yml)
[![codeql](https://github.com/saurhkumar/tablet-mapper/actions/workflows/codeql.yml/badge.svg)](https://github.com/saurhkumar/tablet-mapper/actions/workflows/codeql.yml)
[![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/saurhkumar/tablet-mapper/badge)](https://scorecard.dev/viewer/?uri=github.com/saurhkumar/tablet-mapper)

**Map your pen tablet to one monitor, or all of them, on Linux, Windows and macOS.**

With several monitors, a pen tablet normally covers the whole desktop. Your pen
strokes get squashed across two or three screens, and reaching the right monitor is
awkward. Tablet Mapper lets you pick one monitor in a single click, so the tablet
covers only that screen.

![Tablet Mapper window](docs/screenshot.png)

- **One small file.** A single ~6 MB program. On Linux with X11, it needs nothing
  else: no Python, xsetwacom or xinput.
- **Finds your tablets and monitors** automatically. Each tablet appears as a card
  showing its tools (pen, eraser, touch) and where it's mapped right now. Plug a
  tablet in or out and the list updates by itself.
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

| System | How it maps the tablet | Needs | Status |
|---|---|---|---|
| Linux, X11 session (e.g. "Ubuntu on Xorg") | Directly, through the X server | Nothing | ✅ Tested |
| Linux, Wayland session | Through [OpenTabletDriver] | OpenTabletDriver | 🧪 Experimental |
| Windows 10 / 11 | Through [OpenTabletDriver] | OpenTabletDriver | 🧪 Experimental |
| macOS 11+ (Intel and Apple Silicon) | Through [OpenTabletDriver] | OpenTabletDriver | 🧪 Experimental |

[OpenTabletDriver]: https://opentabletdriver.net

**Why OpenTabletDriver on Windows and macOS?** Those systems have no built-in
setting that another program can change to map a tablet to a monitor. That job
belongs to each brand's own driver (the Wacom, Huion or XP-Pen control panel), and
those drivers have no public way for other apps to change it. OpenTabletDriver is a
free, open-source driver for Wacom, Huion, XP-Pen, Gaomon and many more, and it can
be controlled by other programs. Tablet Mapper drives it for you. Note that
OpenTabletDriver usually replaces the brand's own driver. See its install guide.

"Experimental" means the code is built and type-checked for these systems, and its
OpenTabletDriver handling is tested against recorded output, but it hasn't been
tried on real Windows or Mac hardware yet. Reports are very welcome.

**Tablets:** on Linux X11, anything that shows up as an absolute pen device. That
covers Wacom, Huion, XP-Pen, Gaomon and most others. Elsewhere, anything
OpenTabletDriver supports.

**Keep aspect ratio:** on Wacom tablets under Linux X11, Tablet Mapper uses a
slightly smaller area of the tablet. On other brands it leaves a thin strip of the
screen unused instead. With OpenTabletDriver, use its own "Lock aspect ratio" option.

**On-screen monitor markers** (hover and Identify screens) are Linux X11 only, for now.

Tested on:

| Tablet | System |
|---|---|
| Wacom One by Wacom M (CTL-672) | Ubuntu 22.04, GNOME on X11 |

Got it working on another tablet? Please open an issue or pull request to add it to this list.

## Install

Pick your system. Each download link always gets the newest version. All files, with
checksums, are on the **[Releases page](https://github.com/saurhkumar/tablet-mapper/releases/latest)**.

| 🐧 [Linux](#linux) | 🪟 [Windows](#windows) | 🍎 [macOS](#macos) |
|---|---|---|

### Linux

1. Download **[tablet-mapper-linux-amd64.deb](https://github.com/saurhkumar/tablet-mapper/releases/latest/download/tablet-mapper-linux-amd64.deb)**
   (Ubuntu, Debian, Mint, Pop!_OS), then in the folder you saved it to, run:

   ```sh
   sudo apt install ./tablet-mapper-linux-amd64.deb
   ```

2. Open **Tablet Mapper** from your applications menu.

<details>
<summary><b>Other Linux distributions, or no sudo</b></summary>

Download **[tablet-mapper-linux-x86_64.tar.gz](https://github.com/saurhkumar/tablet-mapper/releases/latest/download/tablet-mapper-linux-x86_64.tar.gz)**, or
do everything in a terminal:

```sh
curl -LO https://github.com/saurhkumar/tablet-mapper/releases/latest/download/tablet-mapper-linux-x86_64.tar.gz
tar xzf tablet-mapper-linux-x86_64.tar.gz
cd tablet-mapper-linux-x86_64
./install.sh
```

This installs to `~/.local/bin` and adds a menu entry. To remove it, run `./install.sh --uninstall`.
To skip installing, run the program directly: `./tablet-mapper`.

</details>

<details>
<summary><b>Pen not mapping? Check X11 or Wayland</b></summary>

Run this in a terminal:

```sh
echo $XDG_SESSION_TYPE
```

If it prints `x11`, you're all set. If it prints `wayland`, either install
[OpenTabletDriver] (Tablet Mapper then uses it automatically), or, on Ubuntu, log
out, click the gear icon ⚙ on the login screen, and choose **"Ubuntu on Xorg"**.

</details>

### Windows

1. Install and start [OpenTabletDriver] by following its Windows guide. Check that
   your pen moves the cursor.
2. Download **[tablet-mapper-windows-x86_64.zip](https://github.com/saurhkumar/tablet-mapper/releases/latest/download/tablet-mapper-windows-x86_64.zip)**,
   unzip it, and run `tablet-mapper.exe`.

<details>
<summary><b>"Windows protected your PC" warning</b></summary>

The program isn't code-signed, because signing certificates cost money, so
SmartScreen may warn you. Click **More info → Run anyway**. To confirm the file is
genuine, see [Security](#security).

</details>

### macOS

1. Install and start [OpenTabletDriver] by following its macOS guide. Check that
   your pen moves the cursor.
2. Download **[tablet-mapper-macos-universal.zip](https://github.com/saurhkumar/tablet-mapper/releases/latest/download/tablet-mapper-macos-universal.zip)**
   (Intel and Apple Silicon), unzip it, and move **Tablet Mapper.app** to *Applications*.
3. The first time, **right-click the app → Open → Open**.

<details>
<summary><b>"App is damaged" or "can't be opened"</b></summary>

The app isn't notarized by Apple, which needs a paid developer account. Run this
once:

```sh
xattr -dr com.apple.quarantine "/Applications/Tablet Mapper.app"
```

</details>

### OpenTabletDriver not found?

Tablet Mapper looks for OpenTabletDriver's console program
(`OpenTabletDriver.Console`) on your `PATH` and in the usual install folders. If it
isn't found, set `TABLET_MAPPER_OTD` to its full path. For example, in Windows
PowerShell:

```powershell
setx TABLET_MAPPER_OTD "C:\Tools\OpenTabletDriver\OpenTabletDriver.Console.exe"
```

## Usage

The window has three tabs.

**✏ Map**: this is where you do the mapping.

1. Plug in your tablet and open **Tablet Mapper**. It appears as a card. If you
   have several tablets, click the one you want to set up.
2. Click the monitor you want, or click the frame around them for **All monitors**.
   The left and right arrow keys also move between them.
   Not sure which one is which? Hover over a monitor, and the real screen lights up
   with its number.
3. Check the bar at the bottom ("✏ tablet ➡ 🖥 monitor"), then click **Apply**.

Each tablet remembers its own monitor. When you select a tablet again, its last
choice is already picked.

**🖥 Screens**: your monitor layout with name, resolution and position.
**Identify screens** shows every monitor's number on the real screens.

**⚙ Settings**: theme (System, Light or Dark), accent colour, and
**"Re-apply my mapping when I log in"**. At login, every connected tablet goes back to
the monitor it remembers.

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

**Nothing happens when I click Apply (Linux)**
You are probably in a Wayland session. See [Pen not mapping? Check X11 or Wayland](#linux).

**"OpenTabletDriver was not found" or "is installed but not running"**
Start OpenTabletDriver first: its background service must be running. If it's
installed somewhere unusual, set `TABLET_MAPPER_OTD`. See
[OpenTabletDriver not found?](#opentabletdriver-not-found).

**A newly plugged-in tablet doesn't appear (OpenTabletDriver)**
Click **Refresh**. With OpenTabletDriver, the list isn't updated automatically.

**The pen moves on the wrong monitor**
Hover over each monitor in the window to see which real screen lights up, then select that one.

**Where are my settings?**

| System | Settings | "Re-apply at login" entry |
|---|---|---|
| Linux | `~/.config/tablet-mapper/config.json` | `~/.config/autostart/tablet-mapper.desktop` |
| Windows | `%APPDATA%\tablet-mapper\config.json` | Registry: `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, value `TabletMapper` |
| macOS | `~/Library/Application Support/tablet-mapper/config.json` | `~/Library/LaunchAgents/io.github.saurhkumar.tablet-mapper.plist` |

## How it works

On Linux X11, Tablet Mapper talks to the X server directly. It reads the monitor layout from
RandR and finds pen devices through XInput 2. It then sets the pen's standard
*Coordinate Transformation Matrix*, the same setting `xinput map-to-output` changes.
On Wacom tablets it also sets the *Wacom Tablet Area* setting, which is used for
"keep aspect ratio."


On Windows, macOS and Linux Wayland, Tablet Mapper runs OpenTabletDriver's console
program with a few fixed commands: `gettablets`, `listdisplays`, `getareas` and
`maptodisplayindex`. OpenTabletDriver then works out the exact screen area itself.

## Build from source

You need [Rust](https://rustup.rs) 1.95 or newer (`rustup update`).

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
    ├── x11_overlay.rs  # on-screen monitor markers (X11)
    └── otd.rs       # Windows / macOS / Wayland, via OpenTabletDriver
```

New platforms, such as Wayland, Windows or macOS, go in `src/backend/` and implement
the `Backend` trait in `backend/mod.rs`.

### Releasing

Releases are automatic. Every merge to `main` that changes the app (anything under
`src/` or `packaging/`, `Cargo.toml`, `Cargo.lock` or `install.sh`) publishes the
next version: the last release's number + 1 (0.1.0, 0.1.1, 0.1.2, ...). Changes to
docs or CI alone don't make a release.

GitHub Actions builds the Linux `.tar.gz` and `.deb`, the Windows `.zip` and the macOS
`.zip`, creates the tag, and publishes the release with `SHA256SUMS`. The notes list the
merged pull requests, plus the matching `CHANGELOG.md` section if there is one. The
download links in [Install](#install) always point at the newest release.

- **Jump to a chosen number** (such as `0.2.0` or `1.0.0`): set `version` in `Cargo.toml`
  (and run `cargo build` so `Cargo.lock` follows) in the same change. A higher number
  there wins over the automatic +1.
- **Release by hand:** Actions tab → **release** → **Run workflow**.

## Security

- **Found a security problem?** Please report it privately. See [SECURITY.md](SECURITY.md).
- **Checking a download:** every release file has a signed build attestation and
  a `SHA256SUMS` file. To confirm a file was built by this repository's CI:

  ```sh
  gh attestation verify tablet-mapper-linux-x86_64.tar.gz --repo saurhkumar/tablet-mapper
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
