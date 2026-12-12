//! The interface every platform backend implements, plus the shared data types.
//! Only X11 exists today; Wayland / Windows / macOS can be added beside it.

pub mod x11;
mod x11_overlay;

use crate::mapping::{Rect, TabletArea};

/// Errors are plain messages: they end up shown to the user either way.
pub type Result<T> = std::result::Result<T, String>;

/// One connected monitor.
#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    /// Connector name as the system knows it, e.g. "DP-4" or "HDMI-0".
    pub name: String,
    /// Where the monitor sits on the desktop, in pixels.
    pub rect: Rect,
    /// Whether this is the primary monitor.
    pub primary: bool,
}

/// A monitor marked on screen (frame + big number), used to show which is which.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MonitorMark {
    /// Number to show: the monitor's 1-based position in the monitor list.
    pub number: usize,
    /// The monitor's area on the desktop.
    pub rect: Rect,
}

impl MonitorMark {
    /// Marks for every monitor, numbered 1, 2, 3...
    pub fn all(monitors: &[Monitor]) -> Vec<Self> {
        monitors.iter().enumerate().map(|(i, m)| Self { number: i + 1, rect: m.rect }).collect()
    }
}

/// One input device belonging to a tablet (the pen tip, the eraser, ...).
#[derive(Clone, Debug, PartialEq)]
pub struct TabletDevice {
    /// Backend-specific device id (XInput device id on X11).
    pub id: u16,
    /// Full device name, e.g. "Wacom One by Wacom M Pen stylus".
    pub name: String,
    /// The tool's full sensing area.
    pub area: TabletArea,
    /// Whether the driver lets us crop the active tablet area (Wacom driver),
    /// which gives a better "keep aspect ratio" result.
    pub can_crop: bool,
}

/// A physical tablet: the devices that share one name prefix.
#[derive(Clone, Debug, PartialEq)]
pub struct Tablet {
    /// Display name, e.g. "Wacom One by Wacom M Pen".
    pub name: String,
    /// The devices that make up this tablet; all are mapped together.
    pub devices: Vec<TabletDevice>,
}

/// What a platform must provide.
pub trait Backend {
    /// The whole desktop (all monitors together), in pixels.
    fn desktop(&self) -> Result<Rect>;
    /// Connected monitors, sorted left-to-right then top-to-bottom.
    fn monitors(&self) -> Result<Vec<Monitor>>;
    /// Connected pen tablets.
    fn tablets(&self) -> Result<Vec<Tablet>>;
    /// Map every device of `tablet` onto `target` (desktop pixels).
    fn map_tablet(&self, tablet: &Tablet, target: Rect, keep_aspect: bool) -> Result<()>;
    /// Briefly show a big number on each monitor (1 = first in the list).
    /// Runs in the background; join the handle to wait until it is gone.
    fn identify(&self, monitors: &[Monitor]) -> std::thread::JoinHandle<()>;
    /// Keep markers on exactly these monitors (empty = none) until called again.
    fn highlight(&self, marks: &[MonitorMark]);
}

/// Open the backend for the current session.
pub fn open() -> Result<Box<dyn Backend>> {
    Ok(Box::new(x11::X11Backend::connect()?))
}

/// True when the user is in a Wayland session, where X11 mapping has no effect.
pub fn is_wayland_session() -> bool {
    std::env::var("XDG_SESSION_TYPE").is_ok_and(|v| v.eq_ignore_ascii_case("wayland"))
}
