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
    /// Frame / background colour as 0xRRGGBB (digits are white).
    pub color: u32,
}

impl MonitorMark {
    /// Marks for every monitor, numbered 1, 2, 3...
    pub fn all(monitors: &[Monitor], color: u32) -> Vec<Self> {
        monitors.iter().enumerate().map(|(i, m)| Self { number: i + 1, rect: m.rect, color }).collect()
    }
}

/// What kind of tool an input device is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ToolKind {
    /// Pen tip / stylus.
    Pen,
    /// The pen's eraser end.
    Eraser,
    /// Finger touch.
    Touch,
    /// Puck / tablet mouse.
    Puck,
    /// Anything else with absolute X/Y.
    Other,
}

impl ToolKind {
    /// Guess the tool from a device name such as "Wacom One by Wacom M Pen eraser".
    pub fn from_device_name(name: &str) -> Self {
        let n = name.to_lowercase();
        if n.contains("eraser") {
            ToolKind::Eraser
        } else if n.contains("touch") || n.contains("finger") {
            ToolKind::Touch
        } else if n.contains("cursor") || n.contains("puck") || n.contains("mouse") {
            ToolKind::Puck
        } else if n.contains("stylus") || n.contains("pen") {
            ToolKind::Pen
        } else {
            ToolKind::Other
        }
    }

    /// Short label with an icon, for the window.
    pub fn label(self) -> &'static str {
        match self {
            ToolKind::Pen => "✏ Pen",
            ToolKind::Eraser => "⌫ Eraser",
            ToolKind::Touch => "👆 Touch",
            ToolKind::Puck => "🖱 Puck",
            ToolKind::Other => "◇ Tool",
        }
    }
}

/// One input device belonging to a tablet (the pen tip, the eraser, ...).
#[derive(Clone, Debug, PartialEq)]
pub struct TabletDevice {
    /// Backend-specific device id (XInput device id on X11).
    pub id: u16,
    /// Full device name, e.g. "Wacom One by Wacom M Pen stylus".
    pub name: String,
    /// What the device is (pen, eraser, ...).
    pub kind: ToolKind,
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

impl Tablet {
    /// The distinct tool kinds of this tablet, pen first.
    pub fn tools(&self) -> Vec<ToolKind> {
        let mut kinds: Vec<ToolKind> = self.devices.iter().map(|d| d.kind).collect();
        kinds.sort();
        kinds.dedup();
        kinds
    }
}

/// What a platform must provide.
pub trait Backend {
    /// The whole desktop (all monitors together), in pixels.
    fn desktop(&self) -> Result<Rect>;
    /// Connected monitors, sorted left-to-right then top-to-bottom.
    fn monitors(&self) -> Result<Vec<Monitor>>;
    /// Connected pen tablets.
    fn tablets(&self) -> Result<Vec<Tablet>>;
    /// Where `tablet` currently points, in desktop pixels; `None` when it
    /// cannot be read or is rotated/skewed.
    fn mapped_region(&self, tablet: &Tablet) -> Option<Rect>;
    /// Map every device of `tablet` onto `target` (desktop pixels).
    fn map_tablet(&self, tablet: &Tablet, target: Rect, keep_aspect: bool) -> Result<()>;
    /// Briefly show these markers (e.g. `MonitorMark::all`).
    /// Runs in the background; join the handle to wait until they are gone.
    fn identify(&self, marks: &[MonitorMark]) -> std::thread::JoinHandle<()>;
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

#[cfg(test)]
mod tests {
    use super::ToolKind;

    #[test]
    fn tool_kind_from_device_names() {
        assert_eq!(ToolKind::from_device_name("Wacom One by Wacom M Pen stylus"), ToolKind::Pen);
        assert_eq!(ToolKind::from_device_name("Wacom One by Wacom M Pen eraser"), ToolKind::Eraser);
        assert_eq!(ToolKind::from_device_name("Wacom Intuos Pro M Finger touch"), ToolKind::Touch);
        assert_eq!(ToolKind::from_device_name("Wacom Intuos4 6x9 cursor"), ToolKind::Puck);
        assert_eq!(ToolKind::from_device_name("HUION Huion Tablet_H640P Pen"), ToolKind::Pen);
    }
}
