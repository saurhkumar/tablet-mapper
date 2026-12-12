//! Look and feel: light / dark / system theme and a few calm accent colours.
//! Soft charcoal (dark) and warm paper (light) backgrounds, muted accents,
//! and no pure white-on-black text, to be easy on the eyes.

use eframe::egui::{Color32, Stroke, Visuals};
use serde::{Deserialize, Serialize};

/// Which theme to show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeChoice {
    /// Follow the desktop's light/dark setting.
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

impl ThemeChoice {
    pub const ALL: [ThemeChoice; 3] = [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark];

    pub fn label(self) -> &'static str {
        match self {
            ThemeChoice::System => "💻 System",
            ThemeChoice::Light => "☀ Light",
            ThemeChoice::Dark => "🌙 Dark",
        }
    }
}

/// Accent colour, used for the selected monitor, buttons and screen markers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Accent {
    /// Muted green: the calmest.
    #[default]
    Sage,
    /// Soft teal blue.
    Ocean,
    /// Soft lavender.
    Dusk,
    /// Warm sand.
    Sand,
}

/// The two shades of one accent.
struct AccentShades {
    /// Lighter shade, for dark backgrounds.
    on_dark: Color32,
    /// Deeper shade, for light backgrounds and on-screen markers.
    on_light: Color32,
}

impl Accent {
    pub const ALL: [Accent; 4] = [Accent::Sage, Accent::Ocean, Accent::Dusk, Accent::Sand];

    pub fn label(self) -> &'static str {
        match self {
            Accent::Sage => "Sage",
            Accent::Ocean => "Ocean",
            Accent::Dusk => "Dusk",
            Accent::Sand => "Sand",
        }
    }

    fn shades(self) -> AccentShades {
        let (on_dark, on_light) = match self {
            Accent::Sage => (Color32::from_rgb(0x8f, 0xbf, 0xa3), Color32::from_rgb(0x4f, 0x8a, 0x6c)),
            Accent::Ocean => (Color32::from_rgb(0x82, 0xb4, 0xcc), Color32::from_rgb(0x3d, 0x7a, 0x96)),
            Accent::Dusk => (Color32::from_rgb(0xa9, 0xa6, 0xdc), Color32::from_rgb(0x62, 0x5f, 0xa8)),
            Accent::Sand => (Color32::from_rgb(0xd9, 0xb7, 0x7e), Color32::from_rgb(0x96, 0x70, 0x2e)),
        };
        AccentShades { on_dark, on_light }
    }

    /// The accent to use in the window.
    pub fn color(self, dark: bool) -> Color32 {
        let s = self.shades();
        if dark { s.on_dark } else { s.on_light }
    }

    /// The accent for on-screen markers (white digits on it), as 0xRRGGBB.
    pub fn marker_rgb(self) -> u32 {
        let c = self.shades().on_light;
        (c.r() as u32) << 16 | (c.g() as u32) << 8 | c.b() as u32
    }
}

/// Text colour that reads well on `bg`.
pub fn text_on(bg: Color32) -> Color32 {
    let luminance = 0.2126 * bg.r() as f32 + 0.7152 * bg.g() as f32 + 0.0722 * bg.b() as f32;
    if luminance > 140.0 { palette(true).bg } else { Color32::WHITE }
}

/// Base colours of one theme.
struct Palette {
    /// Window background.
    bg: Color32,
    /// Popups and tooltips.
    surface: Color32,
    /// Text fields and the like.
    input: Color32,
    /// Buttons and tiles at rest.
    widget: Color32,
    /// Buttons and tiles under the pointer.
    widget_hover: Color32,
    /// Buttons and tiles being pressed.
    widget_active: Color32,
    /// Thin lines and outlines.
    border: Color32,
    /// Normal text.
    text: Color32,
}

fn palette(dark: bool) -> Palette {
    if dark {
        // Soft charcoal with a hint of green-grey.
        Palette {
            bg: Color32::from_rgb(0x1f, 0x23, 0x26),
            surface: Color32::from_rgb(0x26, 0x2b, 0x2f),
            input: Color32::from_rgb(0x18, 0x1b, 0x1e),
            widget: Color32::from_rgb(0x2f, 0x35, 0x3a),
            widget_hover: Color32::from_rgb(0x38, 0x40, 0x46),
            widget_active: Color32::from_rgb(0x41, 0x4a, 0x51),
            border: Color32::from_rgb(0x3a, 0x41, 0x47),
            text: Color32::from_rgb(0xd6, 0xdb, 0xd8),
        }
    } else {
        // Warm paper.
        Palette {
            bg: Color32::from_rgb(0xf4, 0xf2, 0xed),
            surface: Color32::from_rgb(0xfb, 0xfa, 0xf7),
            input: Color32::from_rgb(0xff, 0xff, 0xff),
            widget: Color32::from_rgb(0xe6, 0xe3, 0xdc),
            widget_hover: Color32::from_rgb(0xdc, 0xd8, 0xcf),
            widget_active: Color32::from_rgb(0xd0, 0xcb, 0xc0),
            border: Color32::from_rgb(0xd3, 0xce, 0xc4),
            text: Color32::from_rgb(0x3b, 0x41, 0x46),
        }
    }
}

/// Full egui visuals for a theme + accent.
pub fn visuals(dark: bool, accent: Accent) -> Visuals {
    let p = palette(dark);
    let a = accent.color(dark);
    let mut v = if dark { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = p.bg;
    v.window_fill = p.surface;
    v.faint_bg_color = p.surface;
    v.extreme_bg_color = p.input;
    v.window_stroke = Stroke::new(1.0_f32, p.border);
    v.override_text_color = Some(p.text);
    v.hyperlink_color = a;
    v.selection.bg_fill = a.gamma_multiply(0.45);
    v.selection.stroke = Stroke::new(1.0_f32, a);

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.bg;
    w.noninteractive.weak_bg_fill = p.bg;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    for (state, fill) in [
        (&mut w.inactive, p.widget),
        (&mut w.hovered, p.widget_hover),
        (&mut w.active, p.widget_active),
        (&mut w.open, p.widget_hover),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.fg_stroke = Stroke::new(state.fg_stroke.width, p.text);
    }
    // Outline controls at rest so checkboxes and radio buttons stay visible.
    w.inactive.bg_stroke = Stroke::new(1.0_f32, if dark { p.border } else { p.widget_active });
    w.hovered.bg_stroke = Stroke::new(1.0_f32, a.gamma_multiply(0.7));
    w.active.bg_stroke = Stroke::new(1.0_f32, a);
    v
}

/// Ask the desktop whether it prefers dark. `None` if it cannot tell.
/// Linux: two fixed, read-only queries; nothing user-supplied is passed.
/// Windows / macOS: `None`, because the GUI library reads the system theme itself there.
pub fn system_prefers_dark() -> Option<bool> {
    #[cfg(target_os = "linux")]
    {
        portal_prefers_dark().or_else(gnome_prefers_dark)
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// The cross-desktop setting (GNOME, KDE, ...) via the freedesktop portal.
#[cfg(target_os = "linux")]
fn portal_prefers_dark() -> Option<bool> {
    let out = std::process::Command::new("dbus-send")
        .args([
            "--session",
            "--print-reply=literal",
            "--reply-timeout=500",
            "--dest=org.freedesktop.portal.Desktop",
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.Settings.Read",
            "string:org.freedesktop.appearance",
            "string:color-scheme",
        ])
        .output()
        .ok()?;
    // Reply ends in "uint32 N": 1 = prefer dark, 2 = prefer light, 0 = no preference.
    match String::from_utf8_lossy(&out.stdout).split_whitespace().last()? {
        "1" => Some(true),
        "2" => Some(false),
        _ => None,
    }
}

/// GNOME's own setting, for desktops without the portal.
#[cfg(target_os = "linux")]
fn gnome_prefers_dark() -> Option<bool> {
    let out = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "color-scheme"])
        .output()
        .ok()?;
    let value = String::from_utf8_lossy(&out.stdout);
    out.status.success().then(|| value.contains("dark"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_contrasts_with_accents() {
        for accent in Accent::ALL {
            // Light accents (dark theme) get dark text; deep ones get white.
            assert_ne!(text_on(accent.color(true)), Color32::WHITE, "{accent:?}");
            assert_eq!(text_on(accent.color(false)), Color32::WHITE, "{accent:?}");
        }
    }

    #[test]
    fn marker_rgb_matches_deep_shade() {
        assert_eq!(Accent::Sage.marker_rgb(), 0x4f8a6c);
    }
}
