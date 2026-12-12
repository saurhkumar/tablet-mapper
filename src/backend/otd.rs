//! OpenTabletDriver backend, for Windows, macOS and Linux Wayland.
//!
//! These systems have no standard setting a program can change to map a tablet
//! (on Windows/macOS that belongs to each vendor's driver). OpenTabletDriver
//! (https://opentabletdriver.net) is an open-source driver for Wacom, Huion,
//! XP-Pen and others with a console client. We run that client with fixed
//! commands: `gettablets`, `listdisplays`, `getareas` and `maptodisplayindex`.
//! OpenTabletDriver works out the screen coordinates itself.
//!
//! The exact wording of its output is not documented, so parsing is lenient.

use std::cell::RefCell;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use super::{Backend, Monitor, MonitorMark, Result, Tablet, TabletDevice, ToolKind};
use crate::mapping::{Rect, TabletArea};

/// Environment variable with the full path of the console client, for
/// installs in unusual places.
pub const PATH_ENV: &str = "TABLET_MAPPER_OTD";

/// How long a display list is reused (one refresh asks for it several times;
/// each call starts the OpenTabletDriver console program).
const DISPLAY_CACHE: Duration = Duration::from_secs(2);

/// Size used to draw a display whose size could not be read.
const FALLBACK_SIZE: (f64, f64) = (1920.0, 1080.0);

/// A display list and when it was read.
struct CachedDisplays {
    /// When `listdisplays` ran.
    at: Instant,
    /// What it returned.
    displays: Vec<OtdDisplay>,
}

/// One display as OpenTabletDriver lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct OtdDisplay {
    /// Index to pass to `maptodisplayindex`.
    pub index: usize,
    /// The text OpenTabletDriver printed for it.
    pub label: String,
    /// Short name: the label without its size / position part.
    pub name: String,
    /// Where it is, when the label says so; otherwise a stand-in layout.
    pub rect: Rect,
    /// The "whole desktop" entry rather than a real monitor.
    pub is_virtual: bool,
}

/// Talks to OpenTabletDriver through its console client.
pub struct OtdBackend {
    /// The console client executable.
    exe: PathBuf,
    /// Last display list, reused briefly.
    displays: RefCell<Option<CachedDisplays>>,
}

/// Explain what to install when the console client cannot be found.
#[cfg_attr(target_os = "linux", allow(dead_code))] // Linux falls back to X11 instead
pub fn not_found_message() -> String {
    format!(
        "OpenTabletDriver was not found. On this system Tablet Mapper uses it to map tablets: \
         install it from https://opentabletdriver.net and start it. If it is installed somewhere \
         unusual, set {PATH_ENV} to the full path of its console program (OpenTabletDriver.Console)."
    )
}

impl OtdBackend {
    /// Find an installed console client.
    pub fn find() -> Option<Self> {
        candidates().into_iter().find(|p| p.is_file()).map(|exe| Self { exe, displays: RefCell::new(None) })
    }

    /// Run the console client with fixed arguments; return what it printed.
    fn run(&self, args: &[&str]) -> Result<String> {
        let mut cmd = Command::new(&self.exe);
        cmd.args(args);
        #[cfg(windows)]
        {
            // Do not flash a console window.
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let out = cmd.output().map_err(|e| format!("Cannot run {}: {e}", self.exe.display()))?;
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&out.stderr);
        if stderr.contains("Daemon not running") {
            return Err(
                "OpenTabletDriver is installed but not running. Start OpenTabletDriver, then press Refresh.".into()
            );
        }
        if !out.status.success() {
            return Err(format!("OpenTabletDriver: {}", stderr.trim()));
        }
        Ok(stdout)
    }

    fn displays(&self) -> Result<Vec<OtdDisplay>> {
        if let Some(c) = self.displays.borrow().as_ref()
            && c.at.elapsed() < DISPLAY_CACHE
        {
            return Ok(c.displays.clone());
        }
        let displays = parse_displays(&self.run(&["listdisplays"])?);
        *self.displays.borrow_mut() = Some(CachedDisplays { at: Instant::now(), displays: displays.clone() });
        Ok(displays)
    }
}

impl Backend for OtdBackend {
    fn name(&self) -> &'static str {
        "OpenTabletDriver"
    }

    fn can_mark_screens(&self) -> bool {
        false
    }

    fn cheap_scan(&self) -> bool {
        false
    }

    fn handles_aspect(&self) -> bool {
        false
    }

    fn desktop(&self) -> Result<Rect> {
        let displays = self.displays()?;
        if let Some(v) = displays.iter().find(|d| d.is_virtual) {
            return Ok(v.rect);
        }
        Ok(bounding_box(displays.iter().map(|d| d.rect)))
    }

    fn monitors(&self) -> Result<Vec<Monitor>> {
        let displays = self.displays()?;
        let first = displays.iter().find(|d| !d.is_virtual).map(|d| d.index);
        Ok(displays
            .into_iter()
            .filter(|d| !d.is_virtual)
            .map(|d| Monitor { name: d.name, rect: d.rect, primary: Some(d.index) == first })
            .collect())
    }

    fn tablets(&self) -> Result<Vec<Tablet>> {
        Ok(parse_tablets(&self.run(&["gettablets"])?)
            .into_iter()
            .enumerate()
            .map(|(i, name)| Tablet {
                devices: vec![TabletDevice {
                    id: i as u16,
                    name: name.clone(),
                    kind: ToolKind::Pen,
                    // OpenTabletDriver handles the tablet area itself.
                    area: TabletArea { min_x: 0.0, min_y: 0.0, max_x: 1.0, max_y: 1.0, res_x: 0.0, res_y: 0.0 },
                    can_crop: false,
                }],
                name,
            })
            .collect())
    }

    fn mapped_region(&self, tablet: &Tablet) -> Option<Rect> {
        parse_display_area(&self.run(&["getareas", &tablet.name]).ok()?)
    }

    fn map_tablet(&self, tablet: &Tablet, target: Rect, _keep_aspect: bool) -> Result<()> {
        // "Keep aspect ratio" is OpenTabletDriver's own "Lock aspect ratio" option.
        let displays = self.displays()?;
        let desktop = displays.iter().find(|d| d.is_virtual).map(|d| d.rect);
        let index = displays
            .iter()
            .find(|d| !d.is_virtual && same_rect(d.rect, target))
            .or_else(|| displays.iter().find(|d| d.is_virtual && desktop.is_some_and(|r| same_rect(r, target))))
            .map(|d| d.index);
        let index = match index {
            Some(i) => i,
            // No "whole desktop" entry: set the area directly (centre-anchored).
            None => {
                let (w, h) = (target.w.to_string(), target.h.to_string());
                let (cx, cy) = ((target.x + target.w / 2.0).to_string(), (target.y + target.h / 2.0).to_string());
                self.run(&["setdisplayarea", &tablet.name, &w, &h, &cx, &cy])?;
                return Ok(());
            }
        };
        self.run(&["maptodisplayindex", &tablet.name, &index.to_string()])?;
        Ok(())
    }

    fn identify(&self, _marks: &[MonitorMark]) -> std::thread::JoinHandle<()> {
        std::thread::spawn(|| {}) // on-screen markers: X11 only for now
    }

    fn highlight(&self, _marks: &[MonitorMark]) {}
}

/// Where the console client may be installed, most specific first.
fn candidates() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Some(p) = std::env::var_os(PATH_ENV) {
        paths.push(PathBuf::from(p));
    }
    let names: &[&str] =
        if cfg!(windows) { &["OpenTabletDriver.Console.exe"] } else { &["OpenTabletDriver.Console", "otd"] };
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            paths.extend(names.iter().map(|n| dir.join(n)));
        }
    }
    let env_dir = |var: &str| std::env::var_os(var).map(PathBuf::from);
    let mut dirs: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        for var in ["LOCALAPPDATA", "ProgramFiles", "ProgramFiles(x86)", "USERPROFILE"] {
            if let Some(d) = env_dir(var) {
                dirs.push(d.join("OpenTabletDriver"));
                dirs.push(d.join("Programs").join("OpenTabletDriver"));
            }
        }
    } else if cfg!(target_os = "macos") {
        dirs.push(PathBuf::from("/Applications/OpenTabletDriver.app/Contents/MacOS"));
        if let Some(home) = env_dir("HOME") {
            dirs.push(home.join("Applications/OpenTabletDriver.app/Contents/MacOS"));
        }
    } else {
        dirs.extend(
            ["/usr/lib/opentabletdriver", "/usr/share/OpenTabletDriver", "/opt/OpenTabletDriver"].map(PathBuf::from),
        );
    }
    for d in dirs {
        paths.extend(names.iter().map(|n| d.join(n)));
    }
    // Never run a program found through a relative PATH entry such as "." (it
    // would depend on the folder Tablet Mapper was started from).
    paths.retain(|p| p.is_absolute());
    paths
}

/// `gettablets` prints one tablet per line: "Name (Vendor/Product IDs: [...]".
pub fn parse_tablets(text: &str) -> Vec<String> {
    text.lines()
        .map(|l| l.split(" (Vendor/Product IDs").next().unwrap_or("").trim())
        .filter(|n| !n.is_empty())
        .map(str::to_string)
        .collect()
}

/// `listdisplays` prints "N: <display>" lines. Sizes and positions are read
/// from the label when it has them ("1920x1080", then an "X, Y" pair);
/// otherwise displays are laid out side by side so they can still be drawn.
pub fn parse_displays(text: &str) -> Vec<OtdDisplay> {
    let mut next_x = 0.0;
    let mut displays = Vec::new();
    for line in text.lines() {
        let Some((index, label)) = line.split_once(':') else { continue };
        let Ok(index) = index.trim().parse::<usize>() else { continue };
        let label = label.trim().to_string();
        let name = label.split(" (").next().unwrap_or(&label).trim().to_string();
        let is_virtual = label.to_lowercase().contains("virtual");
        let rect = parse_rect(&label).unwrap_or_else(|| {
            let (w, h) = FALLBACK_SIZE;
            let r = Rect { x: if is_virtual { 0.0 } else { next_x }, y: 0.0, w, h };
            if !is_virtual {
                next_x += w;
            }
            r
        });
        displays.push(OtdDisplay { index, label, name, rect, is_virtual });
    }
    // A stand-in "whole desktop" must cover the stand-in monitors.
    let real: Vec<Rect> = displays.iter().filter(|d| !d.is_virtual).map(|d| d.rect).collect();
    for d in displays.iter_mut().filter(|d| d.is_virtual && parse_rect(&d.label).is_none()) {
        d.rect = bounding_box(real.iter().copied());
    }
    displays
}

/// `getareas` prints "Display area: ..." with width, height and centre X, Y.
pub fn parse_display_area(text: &str) -> Option<Rect> {
    let line = text.lines().find(|l| l.trim_start().to_lowercase().starts_with("display area"))?;
    let n = numbers(line.split_once(':')?.1);
    let [w, h, cx, cy] = n.get(..4)?.try_into().ok()?;
    (w > 0.0 && h > 0.0).then(|| Rect { x: cx - w / 2.0, y: cy - h / 2.0, w, h })
}

/// "1920x1080" plus an optional "X, Y" (or "@X,Y") position after it.
fn parse_rect(label: &str) -> Option<Rect> {
    let bytes = label.as_bytes();
    let x_at = (1..bytes.len().saturating_sub(1)).find(|&i| {
        (bytes[i] == b'x' || bytes[i] == b'X') && bytes[i - 1].is_ascii_digit() && bytes[i + 1].is_ascii_digit()
    })?;
    let before = &label[..x_at];
    let w: f64 = before[before.rfind(|c: char| !c.is_ascii_digit()).map_or(0, |i| i + 1)..].parse().ok()?;
    let after = numbers(&label[x_at + 1..]);
    let h = *after.first()?;
    let (x, y) = match after.get(1..3) {
        Some([x, y]) => (*x, *y),
        _ => (0.0, 0.0),
    };
    (w > 0.0 && h > 0.0).then_some(Rect { x, y, w, h })
}

/// Every number in `text`, in order (handles "-1920", "12.5").
fn numbers(text: &str) -> Vec<f64> {
    let mut out = Vec::new();
    let mut current = String::new();
    for c in text.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() || c == '.' || (c == '-' && current.is_empty()) {
            current.push(c);
        } else {
            if let Ok(n) = current.parse() {
                out.push(n);
            }
            current.clear();
        }
    }
    out
}

fn bounding_box(rects: impl Iterator<Item = Rect>) -> Rect {
    let mut b: Option<Rect> = None;
    for r in rects {
        b = Some(match b {
            None => r,
            Some(a) => {
                let (x, y) = (a.x.min(r.x), a.y.min(r.y));
                Rect { x, y, w: (a.x + a.w).max(r.x + r.w) - x, h: (a.y + a.h).max(r.y + r.h) - y }
            }
        });
    }
    b.unwrap_or(Rect { x: 0.0, y: 0.0, w: FALLBACK_SIZE.0, h: FALLBACK_SIZE.1 })
}

fn same_rect(a: Rect, b: Rect) -> bool {
    (a.x - b.x).abs() < 1.0 && (a.y - b.y).abs() < 1.0 && (a.w - b.w).abs() < 1.0 && (a.h - b.h).abs() < 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_absolute_candidates() {
        assert!(candidates().iter().all(|p| p.is_absolute()));
    }

    #[test]
    fn tablets_from_gettablets() {
        let out = "Wacom CTL-672 (Vendor/Product IDs: [1386/891 (056a/037b)]\nXP-Pen Deco 01 V2 (Vendor/Product IDs: [10429/2307 (28bd/0903)]\n\n";
        assert_eq!(parse_tablets(out), ["Wacom CTL-672", "XP-Pen Deco 01 V2"]);
    }

    #[test]
    fn displays_with_sizes_and_positions() {
        let out = "0: Virtual Display (3840x1080@0,0)\n1: \\\\.\\DISPLAY1 (1920x1080@0,0)\n2: \\\\.\\DISPLAY2 (1920x1080@1920,0)\n";
        let d = parse_displays(out);
        assert_eq!(d.len(), 3);
        assert!(d[0].is_virtual);
        assert_eq!(d[0].rect, Rect { x: 0.0, y: 0.0, w: 3840.0, h: 1080.0 });
        assert_eq!(d[2].rect, Rect { x: 1920.0, y: 0.0, w: 1920.0, h: 1080.0 });
        assert_eq!(d[2].index, 2);
        assert_eq!(d[2].name, "\\\\.\\DISPLAY2");
    }

    #[test]
    fn negative_positions() {
        let d = parse_displays("1: Display 2 2560x1440 at -2560, 0\n");
        assert_eq!(d[0].rect, Rect { x: -2560.0, y: 0.0, w: 2560.0, h: 1440.0 });
    }

    #[test]
    fn displays_without_sizes_get_a_stand_in_layout() {
        let d = parse_displays("0: Virtual Display\n1: Primary display\n2: Other display\n");
        assert_eq!(d[1].rect.x, 0.0);
        assert_eq!(d[2].rect.x, 1920.0);
        assert_eq!(d[0].rect, Rect { x: 0.0, y: 0.0, w: 3840.0, h: 1080.0 });
    }

    #[test]
    fn display_area_is_centre_anchored() {
        let out = "Display area: [1920x1080@<2880, 540>:0°]\nTablet area: [152x95@<76, 47.5>:0°]\n";
        assert_eq!(parse_display_area(out), Some(Rect { x: 1920.0, y: 0.0, w: 1920.0, h: 1080.0 }));
        assert_eq!(parse_display_area("nothing useful"), None);
    }
}
