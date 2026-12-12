//! On-screen markers, drawn straight on the X server: a coloured frame around a
//! monitor plus its number in big 7-segment digits. No fonts or toolkits needed.
//! Markers are click-through, so they never steal the mouse.

use x11rb::connection::Connection;
use x11rb::protocol::shape::{self, SK, SO};
use x11rb::protocol::xproto::{self, ConnectionExt as _};
use x11rb::rust_connection::RustConnection;

use super::{MonitorMark, Result};
use crate::mapping::Rect;

/// Marker background / frame colour (0xRRGGBB, TrueColor displays).
const ACCENT: u32 = 0x3d5afe;
/// Digit colour.
const DIGIT: u32 = 0xffffff;
/// Frame thickness as a share of the monitor height.
const FRAME_SHARE: f64 = 0.006;
/// Number box height as a share of the monitor height.
const NUMBER_SHARE: f64 = 0.28;

/// One marker on screen: what it shows and the X windows that draw it.
struct Marker {
    /// The monitor and number shown.
    mark: MonitorMark,
    /// Frame edges and the number box.
    windows: Vec<u32>,
}

/// Owns its own X connection, so markers can be shown from any thread.
pub struct Overlay {
    /// Connection used only for markers.
    conn: RustConnection,
    /// Root window of the default screen.
    root: u32,
    /// Colour depth of the root window (pixmaps must match it).
    depth: u8,
    /// Markers currently on screen.
    shown: Vec<Marker>,
}

type XResult<T> = std::result::Result<T, Box<dyn std::error::Error>>;

impl Overlay {
    pub fn connect() -> Result<Self> {
        let (conn, screen) = x11rb::connect(None).map_err(|e| format!("overlay: {e}"))?;
        let s = &conn.setup().roots[screen];
        let (root, depth) = (s.root, s.root_depth);
        Ok(Self { conn, root, depth, shown: Vec::new() })
    }

    /// Show markers on exactly these monitors; hide all others.
    /// Cheap to call every frame: nothing happens if the set is unchanged.
    pub fn show(&mut self, marks: &[MonitorMark]) {
        if self.shown.iter().map(|m| &m.mark).eq(marks.iter()) {
            return;
        }
        self.clear();
        for &mark in marks {
            match self.draw(mark.number, mark.rect) {
                Ok(windows) => self.shown.push(Marker { mark, windows }),
                Err(e) => eprintln!("overlay: {e}"),
            }
        }
        let _ = self.conn.flush();
    }

    /// Remove every marker.
    pub fn clear(&mut self) {
        for marker in self.shown.drain(..) {
            for w in marker.windows {
                let _ = self.conn.destroy_window(w);
            }
        }
        let _ = self.conn.flush();
    }

    fn draw(&self, number: usize, m: Rect) -> XResult<Vec<u32>> {
        let t = (m.h * FRAME_SHARE).max(6.0);
        let edges = [
            Rect { x: m.x, y: m.y, w: m.w, h: t },
            Rect { x: m.x, y: m.y + m.h - t, w: m.w, h: t },
            Rect { x: m.x, y: m.y, w: t, h: m.h },
            Rect { x: m.x + m.w - t, y: m.y, w: t, h: m.h },
        ];
        let mut windows = Vec::new();
        for e in edges {
            windows.push(self.window(e, xproto::CreateWindowAux::new().background_pixel(ACCENT))?);
        }

        // The number: drawn once into a pixmap that becomes the window's
        // background, so the server repaints it by itself.
        let h = (m.h * NUMBER_SHARE).round();
        let w = (h * 0.68).round();
        let pixmap = self.conn.generate_id()?;
        self.conn.create_pixmap(self.depth, pixmap, self.root, w as u16, h as u16)?;
        let gc = self.conn.generate_id()?;
        self.conn.create_gc(gc, pixmap, &xproto::CreateGCAux::new().foreground(ACCENT))?;
        self.conn.poly_fill_rectangle(
            pixmap,
            gc,
            &[xproto::Rectangle { x: 0, y: 0, width: w as u16, height: h as u16 }],
        )?;
        self.conn.change_gc(gc, &xproto::ChangeGCAux::new().foreground(DIGIT))?;
        self.conn.poly_fill_rectangle(pixmap, gc, &digit_segments(number, w, h))?;
        let rect = Rect { x: m.x + (m.w - w) / 2.0, y: m.y + (m.h - h) / 2.0, w, h };
        windows.push(self.window(rect, xproto::CreateWindowAux::new().background_pixmap(pixmap))?);
        self.conn.free_gc(gc)?;
        self.conn.free_pixmap(pixmap)?; // the window keeps its own reference
        Ok(windows)
    }

    /// A borderless, unmanaged, click-through window.
    fn window(&self, r: Rect, aux: xproto::CreateWindowAux) -> XResult<u32> {
        let win = self.conn.generate_id()?;
        let aux = aux.override_redirect(1);
        let (x, y, w, h) = (r.x as i16, r.y as i16, r.w.max(1.0) as u16, r.h.max(1.0) as u16);
        self.conn.create_window(0, win, self.root, x, y, w, h, 0, xproto::WindowClass::INPUT_OUTPUT, 0, &aux)?;
        // Empty input shape = the mouse passes straight through.
        shape::rectangles(&self.conn, SO::SET, SK::INPUT, xproto::ClipOrdering::UNSORTED, win, 0, 0, &[])?;
        self.conn.map_window(win)?;
        Ok(win)
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.clear();
    }
}

/// Rectangles of a 7-segment digit filling a `w` x `h` box (numbers above 9
/// show their last digit).
fn digit_segments(n: usize, w: f64, h: f64) -> Vec<xproto::Rectangle> {
    let m = (w * 0.2).round(); // margin
    let t = (w * 0.13).round(); // stroke thickness
    let half = ((h - 2.0 * m) / 2.0).round();
    let r = |x: f64, y: f64, rw: f64, rh: f64| xproto::Rectangle {
        x: x as i16,
        y: y as i16,
        width: rw as u16,
        height: rh as u16,
    };
    // Segments a..g: top, upper-right, lower-right, bottom, lower-left, upper-left, middle.
    let seg = [
        r(m, m, w - 2.0 * m, t),
        r(w - m - t, m, t, half),
        r(w - m - t, m + half, t, half),
        r(m, h - m - t, w - 2.0 * m, t),
        r(m, m + half, t, half),
        r(m, m, t, half),
        r(m, m + half - t / 2.0, w - 2.0 * m, t),
    ];
    let on: &[usize] = match n % 10 {
        0 => &[0, 1, 2, 3, 4, 5],
        1 => &[1, 2],
        2 => &[0, 1, 6, 4, 3],
        3 => &[0, 1, 6, 2, 3],
        4 => &[5, 6, 1, 2],
        5 => &[0, 5, 6, 2, 3],
        6 => &[0, 5, 6, 4, 2, 3],
        7 => &[0, 1, 2],
        8 => &[0, 1, 2, 3, 4, 5, 6],
        _ => &[0, 1, 2, 3, 5, 6],
    };
    on.iter().map(|&i| seg[i]).collect()
}

#[cfg(test)]
mod tests {
    use super::digit_segments;

    #[test]
    fn digits_have_expected_segment_counts() {
        let counts: Vec<usize> = (0..10).map(|n| digit_segments(n, 200.0, 300.0).len()).collect();
        assert_eq!(counts, [6, 2, 5, 5, 4, 5, 6, 3, 7, 6]);
    }
}
