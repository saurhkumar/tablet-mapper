//! Linux X11 backend. Talks to the X server directly (RandR for monitors,
//! XInput2 for tablets), so no xsetwacom / xinput / xrandr is needed.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::Display;
use std::time::Duration;

use x11rb::connection::Connection;
use x11rb::protocol::randr;
use x11rb::protocol::xinput::{self, DeviceClassData, DeviceType, ValuatorMode, XIChangePropertyAux};
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, PropMode};
use x11rb::rust_connection::RustConnection;

use super::x11_overlay::Overlay;
use super::{Backend, Monitor, MonitorMark, Result, Tablet, TabletDevice, ToolKind};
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
    /// Hover markers; opened on first use.
    overlay: RefCell<Option<Overlay>>,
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
            Ok(conn.intern_atom(false, name.as_bytes()).map_err(ctx(name))?.reply().map_err(ctx(name))?.atom)
        };
        let atoms = Atoms {
            ctm: intern("Coordinate Transformation Matrix")?,
            wacom_area: intern("Wacom Tablet Area")?,
            float: intern("FLOAT")?,
        };
        Ok(Self { conn, root, atoms, overlay: RefCell::new(None) })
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
        xinput::xi_change_property(
            &self.conn,
            id,
            PropMode::REPLACE,
            prop,
            type_,
            n,
            &XIChangePropertyAux::Data32(values),
        )
        .map_err(|e| e.to_string())?
        .check()
        .map_err(|e| e.to_string())
    }
}

impl Backend for X11Backend {
    fn name(&self) -> &'static str {
        "X11"
    }

    fn desktop(&self) -> Result<Rect> {
        let g = self.conn.get_geometry(self.root).map_err(ctx("desktop size"))?.reply().map_err(ctx("desktop size"))?;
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
                kind: ToolKind::from_device_name(&name),
                name,
                area,
                can_crop: props.contains(&self.atoms.wacom_area),
            });
        }
        Ok(groups.into_iter().map(|(name, devices)| Tablet { name, devices }).collect())
    }

    fn mapped_region(&self, tablet: &Tablet) -> Option<Rect> {
        let dev = tablet.devices.first()?;
        let reply = xinput::xi_get_property(&self.conn, dev.id, false, self.atoms.ctm, self.atoms.float, 0, 9)
            .ok()?
            .reply()
            .ok()?;
        let xinput::XIGetPropertyItems::Data32(raw) = reply.items else { return None };
        let m: Vec<f64> = raw.iter().map(|&v| f32::from_bits(v) as f64).collect();
        // Only plain scale + offset matrices describe a screen rectangle.
        if m.len() != 9 || m[1].abs() > 1e-4 || m[3].abs() > 1e-4 {
            return None;
        }
        let d = self.desktop().ok()?;
        Some(Rect { x: m[2] * d.w, y: m[5] * d.h, w: m[0] * d.w, h: m[4] * d.h })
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

    fn identify(&self, marks: &[MonitorMark]) -> std::thread::JoinHandle<()> {
        let marks = marks.to_vec();
        std::thread::spawn(move || match Overlay::connect() {
            Ok(mut overlay) => {
                overlay.show(&marks);
                std::thread::sleep(Duration::from_millis(2500));
            }
            Err(e) => eprintln!("identify: {e}"),
        })
    }

    fn highlight(&self, marks: &[MonitorMark]) {
        let mut slot = self.overlay.borrow_mut();
        if slot.is_none() {
            if marks.is_empty() {
                return;
            }
            match Overlay::connect() {
                Ok(o) => *slot = Some(o),
                Err(e) => return eprintln!("{e}"),
            }
        }
        if let Some(overlay) = slot.as_mut() {
            overlay.show(marks);
        }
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
