//! Linux X11 backend. Talks to the X server directly (RandR for monitors,
//! XInput2 for tablets), so no xsetwacom / xinput / xrandr is needed.

use std::collections::BTreeMap;
use std::fmt::Display;
use std::time::{Duration, Instant};

use x11rb::connection::Connection;
use x11rb::protocol::xinput::{self, DeviceClassData, DeviceType, ValuatorMode, XIChangePropertyAux};
use x11rb::protocol::xproto::{self, AtomEnum, ConnectionExt as _, PropMode};
use x11rb::protocol::{Event, randr};
use x11rb::rust_connection::RustConnection;

use super::{Backend, Monitor, Result, Tablet, TabletDevice};
use crate::mapping::{self, Rect, TabletArea};

/// XInput "all devices" pseudo device id.
const ALL_DEVICES: u16 = 0;

/// Name suffixes that mark the individual tools of one tablet; stripping them
/// gives the tablet's group name. Longest first.
const TOOL_SUFFIXES: [&str; 8] =
    [" pen stylus", " pen eraser", " finger touch", " stylus", " eraser", " cursor", " touch", " pen"];

/// Atoms (interned names) this backend uses.
struct Atoms {
    /// "Coordinate Transformation Matrix": generic input property, any driver.
    ctm: u32,
    /// "Wacom Tablet Area": Wacom driver's active-area property.
    wacom_area: u32,
    /// "FLOAT": the property type of the matrix.
    float: u32,
}

/// A live connection to the X server.
pub struct X11Backend {
    /// The connection itself.
    conn: RustConnection,
    /// Root window of the default screen.
    root: u32,
    /// Interned atoms.
    atoms: Atoms,
}

/// `.map_err(ctx("monitors"))` turns any error into "monitors: <error>".
fn ctx<E: Display>(what: &'static str) -> impl Fn(E) -> String {
    move |e| format!("{what}: {e}")
}

impl X11Backend {
    pub fn connect() -> Result<Self> {
        let (conn, screen) = x11rb::connect(None)
            .map_err(|e| format!("Cannot connect to the X display ({e}). Is this an X11 session?"))?;
        let root = conn.setup().roots[screen].root;

        xinput::xi_query_version(&conn, 2, 2)
            .map_err(ctx("XInput"))?
            .reply()
            .map_err(|e| format!("The X server has no XInput 2 support: {e}"))?;
        randr::query_version(&conn, 1, 5)
            .map_err(ctx("RandR"))?
            .reply()
            .map_err(|e| format!("The X server has no RandR 1.5 support: {e}"))?;

        let intern = |name: &'static str| -> Result<u32> {
            Ok(conn
                .intern_atom(false, name.as_bytes())
                .map_err(ctx(name))?
                .reply()
                .map_err(ctx(name))?
                .atom)
        };
        let atoms = Atoms {
            ctm: intern("Coordinate Transformation Matrix")?,
            wacom_area: intern("Wacom Tablet Area")?,
            float: intern("FLOAT")?,
        };
        Ok(Self { conn, root, atoms })
    }

    fn atom_name(&self, atom: u32) -> String {
        self.conn
            .get_atom_name(atom)
            .ok()
            .and_then(|c| c.reply().ok())
            .map(|r| String::from_utf8_lossy(&r.name).into_owned())
            .unwrap_or_else(|| format!("monitor-{atom}"))
    }

    fn device_properties(&self, id: u16) -> Vec<u32> {
        xinput::xi_list_properties(&self.conn, id)
            .ok()
            .and_then(|c| c.reply().ok())
            .map(|r| r.properties)
            .unwrap_or_default()
    }

    fn set_property(&self, id: u16, prop: u32, type_: u32, values: Vec<u32>) -> Result<()> {
        let n = values.len() as u32;
        xinput::xi_change_property(&self.conn, id, PropMode::REPLACE, prop, type_, n, &XIChangePropertyAux::Data32(values))
            .map_err(|e| e.to_string())?
            .check()
            .map_err(|e| e.to_string())
    }
}

impl Backend for X11Backend {
    fn desktop(&self) -> Result<Rect> {
        let g = self
            .conn
            .get_geometry(self.root)
            .map_err(ctx("desktop size"))?
            .reply()
            .map_err(ctx("desktop size"))?;
        Ok(Rect { x: 0.0, y: 0.0, w: g.width as f64, h: g.height as f64 })
    }

    fn monitors(&self) -> Result<Vec<Monitor>> {
        let reply = randr::get_monitors(&self.conn, self.root, true)
            .map_err(ctx("monitors"))?
            .reply()
            .map_err(ctx("monitors"))?;
        let mut monitors: Vec<Monitor> = reply
            .monitors
            .iter()
            .map(|m| Monitor {
                name: self.atom_name(m.name),
                rect: Rect { x: m.x as f64, y: m.y as f64, w: m.width as f64, h: m.height as f64 },
                primary: m.primary,
            })
            .collect();
        monitors.sort_by(|a, b| (a.rect.x, a.rect.y).partial_cmp(&(b.rect.x, b.rect.y)).unwrap());
        Ok(monitors)
    }

    fn tablets(&self) -> Result<Vec<Tablet>> {
        let reply = xinput::xi_query_device(&self.conn, ALL_DEVICES)
            .map_err(ctx("input devices"))?
            .reply()
            .map_err(ctx("input devices"))?;

        let mut groups: BTreeMap<String, Vec<TabletDevice>> = BTreeMap::new();
        for info in &reply.infos {
            if info.type_ != DeviceType::SLAVE_POINTER || !info.enabled {
                continue;
            }
            let name = String::from_utf8_lossy(&info.name).into_owned();
            let lower = name.to_lowercase();
            if lower.contains("xtest") || lower.ends_with(" pad") {
                continue;
            }
            // A tablet tool reports absolute X (valuator 0) and Y (valuator 1).
            let axis = |n: u16| {
                info.classes.iter().find_map(|c| match &c.data {
                    DeviceClassData::Valuator(v) if v.number == n && v.mode == ValuatorMode::ABSOLUTE => Some(*v),
                    _ => None,
                })
            };
            let (Some(x), Some(y)) = (axis(0), axis(1)) else { continue };
            let props = self.device_properties(info.deviceid);
            if !props.contains(&self.atoms.ctm) {
                continue;
            }
            let fp = |f: xinput::Fp3232| f.integral as f64 + f.frac as f64 / 4_294_967_296.0;
            let area = TabletArea {
                min_x: fp(x.min),
                min_y: fp(y.min),
                max_x: fp(x.max),
                max_y: fp(y.max),
                res_x: x.resolution as f64,
                res_y: y.resolution as f64,
            };
            if area.max_x <= area.min_x || area.max_y <= area.min_y {
                continue;
            }
            groups.entry(group_name(&name)).or_default().push(TabletDevice {
                id: info.deviceid,
                name,
                area,
                can_crop: props.contains(&self.atoms.wacom_area),
            });
        }
        Ok(groups.into_iter().map(|(name, devices)| Tablet { name, devices }).collect())
    }

    fn map_tablet(&self, tablet: &Tablet, target: Rect, keep_aspect: bool) -> Result<()> {
        let desktop = self.desktop()?;
        let mut failures = Vec::new();
        for dev in &tablet.devices {
            let plan = mapping::plan(desktop, target, &dev.area, keep_aspect, dev.can_crop);
            if let Some(area) = plan.area {
                let values = area.iter().map(|&v| v as u32).collect();
                if let Err(e) = self.set_property(dev.id, self.atoms.wacom_area, AtomEnum::INTEGER.into(), values) {
                    failures.push(format!("{} (area): {e}", dev.name));
                }
            }
            let values = plan.ctm.iter().map(|v| v.to_bits()).collect();
            if let Err(e) = self.set_property(dev.id, self.atoms.ctm, self.atoms.float, values) {
                failures.push(format!("{}: {e}", dev.name));
            }
        }
        if failures.is_empty() { Ok(()) } else { Err(failures.join("; ")) }
    }

    fn identify(&self, monitors: &[Monitor]) -> std::thread::JoinHandle<()> {
        let rects: Vec<Rect> = monitors.iter().map(|m| m.rect).collect();
        std::thread::spawn(move || {
            if let Err(e) = show_numbers(&rects, Duration::from_millis(2500)) {
                eprintln!("identify: {e}");
            }
        })
    }
}

/// "Wacom One by Wacom M Pen stylus" -> "Wacom One by Wacom M".
fn group_name(device: &str) -> String {
    let lower = device.to_lowercase();
    for suffix in TOOL_SUFFIXES {
        if lower.ends_with(suffix) {
            return device[..device.len() - suffix.len()].trim().to_string();
        }
    }
    device.to_string()
}

// ---------------------------------------------------------------------------
// "Identify screens": a borderless window with a big 7-segment digit on each
// monitor. Drawn with plain rectangles, so no fonts are needed.
// ---------------------------------------------------------------------------

/// Size of each identify window, in pixels.
const ID_W: i16 = 300;
const ID_H: i16 = 440;
/// Background colour (0xRRGGBB, TrueColor displays).
const ID_BG: u32 = 0x3d5afe;
/// Digit colour.
const ID_FG: u32 = 0xffffff;

fn show_numbers(monitors: &[Rect], how_long: Duration) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let (conn, screen) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen].root;
    let mut windows = Vec::new();
    for (i, m) in monitors.iter().enumerate() {
        let win = conn.generate_id()?;
        let x = (m.x + (m.w - ID_W as f64) / 2.0) as i16;
        let y = (m.y + (m.h - ID_H as f64) / 2.0) as i16;
        let aux = xproto::CreateWindowAux::new()
            .background_pixel(ID_BG)
            .override_redirect(1)
            .event_mask(xproto::EventMask::EXPOSURE);
        conn.create_window(0, win, root, x, y, ID_W as u16, ID_H as u16, 0, xproto::WindowClass::INPUT_OUTPUT, 0, &aux)?;
        let gc = conn.generate_id()?;
        conn.create_gc(gc, win, &xproto::CreateGCAux::new().foreground(ID_FG))?;
        conn.map_window(win)?;
        windows.push((win, gc, i + 1));
    }
    conn.flush()?;

    let end = Instant::now() + how_long;
    while Instant::now() < end {
        while let Some(event) = conn.poll_for_event()? {
            if let Event::Expose(e) = event {
                if let Some(&(win, gc, n)) = windows.iter().find(|w| w.0 == e.window) {
                    conn.poly_fill_rectangle(win, gc, &digit_segments(n))?;
                    conn.flush()?;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    for (win, gc, _) in windows {
        conn.free_gc(gc)?;
        conn.destroy_window(win)?;
    }
    conn.flush()?;
    Ok(())
}

/// Rectangles of a 7-segment digit, sized for the identify window.
fn digit_segments(n: usize) -> Vec<xproto::Rectangle> {
    let (m, t) = (60i16, 40i16); // margin, stroke thickness
    let half = (ID_H - 2 * m) / 2;
    let r = |x: i16, y: i16, w: i16, h: i16| xproto::Rectangle { x, y, width: w as u16, height: h as u16 };
    // Segments a..g: top, upper-right, lower-right, bottom, lower-left, upper-left, middle.
    let seg = [
        r(m, m, ID_W - 2 * m, t),
        r(ID_W - m - t, m, t, half),
        r(ID_W - m - t, m + half, t, half),
        r(m, ID_H - m - t, ID_W - 2 * m, t),
        r(m, m + half, t, half),
        r(m, m, t, half),
        r(m, m + half - t / 2, ID_W - 2 * m, t),
    ];
    let on: &[usize] = match n {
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
    use super::group_name;

    #[test]
    fn groups_tools_of_one_tablet() {
        assert_eq!(group_name("Wacom One by Wacom M Pen stylus"), "Wacom One by Wacom M");
        assert_eq!(group_name("Wacom One by Wacom M Pen eraser"), "Wacom One by Wacom M");
        assert_eq!(group_name("HUION Huion Tablet_H640P Pen"), "HUION Huion Tablet_H640P");
        assert_eq!(group_name("Some Touchscreen"), "Some Touchscreen");
    }
}
