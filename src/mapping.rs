// Only the Linux X11 backend computes mappings itself; elsewhere the driver does.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

//! Pure mapping maths: turns "this tablet onto that screen region" into the
//! values the display server needs. No I/O here, so it is easy to unit-test.

/// A rectangle in desktop pixel coordinates (the whole desktop starts at 0,0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    /// Left edge, in pixels.
    pub x: f64,
    /// Top edge, in pixels.
    pub y: f64,
    /// Width, in pixels.
    pub w: f64,
    /// Height, in pixels.
    pub h: f64,
}

/// The full sensing area of one tablet tool (pen, eraser...), in device units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabletArea {
    /// Smallest X value the tool reports.
    pub min_x: f64,
    /// Smallest Y value the tool reports.
    pub min_y: f64,
    /// Largest X value the tool reports.
    pub max_x: f64,
    /// Largest Y value the tool reports.
    pub max_y: f64,
    /// Device units per metre along X (0 when the device does not say).
    pub res_x: f64,
    /// Device units per metre along Y (0 when the device does not say).
    pub res_y: f64,
}

impl TabletArea {
    /// Physical width / height ratio of the tablet surface.
    pub fn aspect(&self) -> f64 {
        let (rx, ry) = if self.res_x > 0.0 && self.res_y > 0.0 { (self.res_x, self.res_y) } else { (1.0, 1.0) };
        ((self.max_x - self.min_x) / rx) / ((self.max_y - self.min_y) / ry)
    }

    /// The whole area as [x0, y0, x1, y1], the layout the Wacom driver uses.
    pub fn full(&self) -> [i32; 4] {
        [self.min_x.round() as i32, self.min_y.round() as i32, self.max_x.round() as i32, self.max_y.round() as i32]
    }
}

/// What to send to the display server for one tablet tool.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MappingPlan {
    /// Row-major 3x3 "Coordinate Transformation Matrix" (input property).
    pub ctm: [f32; 9],
    /// Active tablet area [x0, y0, x1, y1] in device units, when the driver
    /// lets us crop the tablet (Wacom driver). `None` when it cannot.
    pub area: Option<[i32; 4]>,
}

/// Work out how to map `tablet` onto `target`, inside a desktop of `desktop`.
///
/// With `keep_aspect`, shapes are not stretched: if the driver can crop the
/// tablet (`can_crop`), a strip of the tablet is left unused; otherwise a
/// strip of the screen region is left unreachable.
pub fn plan(desktop: Rect, target: Rect, tablet: &TabletArea, keep_aspect: bool, can_crop: bool) -> MappingPlan {
    let mut region = target;
    let mut area = can_crop.then(|| tablet.full());

    if keep_aspect {
        let screen_aspect = target.w / target.h;
        let tablet_aspect = tablet.aspect();
        if can_crop {
            area = Some(crop_tablet(tablet, screen_aspect));
        } else if tablet_aspect > screen_aspect {
            // Tablet is wider than the screen: use less screen height.
            let h = target.w / tablet_aspect;
            region.y += (target.h - h) / 2.0;
            region.h = h;
        } else {
            // Tablet is taller than the screen: use less screen width.
            let w = target.h * tablet_aspect;
            region.x += (target.w - w) / 2.0;
            region.w = w;
        }
    }

    MappingPlan {
        ctm: [
            (region.w / desktop.w) as f32,
            0.0,
            (region.x / desktop.w) as f32,
            0.0,
            (region.h / desktop.h) as f32,
            (region.y / desktop.h) as f32,
            0.0,
            0.0,
            1.0,
        ],
        area,
    }
}

/// The centred part of the tablet whose physical shape matches `screen_aspect`.
fn crop_tablet(t: &TabletArea, screen_aspect: f64) -> [i32; 4] {
    let (w, h) = (t.max_x - t.min_x, t.max_y - t.min_y);
    // Convert between "device units along X" and "along Y".
    let units_ratio = if t.res_x > 0.0 && t.res_y > 0.0 { t.res_x / t.res_y } else { 1.0 };
    let (x0, y0, x1, y1) = if t.aspect() > screen_aspect {
        let new_w = (h * units_ratio * screen_aspect).min(w);
        let x0 = t.min_x + (w - new_w) / 2.0;
        (x0, t.min_y, x0 + new_w, t.max_y)
    } else {
        let new_h = (w / units_ratio / screen_aspect).min(h);
        let y0 = t.min_y + (h - new_h) / 2.0;
        (t.min_x, y0, t.max_x, y0 + new_h)
    };
    [x0.round() as i32, y0.round() as i32, x1.round() as i32, y1.round() as i32]
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESKTOP: Rect = Rect { x: 0.0, y: 0.0, w: 8192.0, h: 2304.0 };
    const LEFT: Rect = Rect { x: 0.0, y: 0.0, w: 4096.0, h: 2304.0 };
    const RIGHT: Rect = Rect { x: 4096.0, y: 0.0, w: 4096.0, h: 2304.0 };
    // Wacom One M: 216 x 135 mm, 16:10.
    const WACOM_ONE_M: TabletArea =
        TabletArea { min_x: 0.0, min_y: 0.0, max_x: 21600.0, max_y: 13500.0, res_x: 100000.0, res_y: 100000.0 };

    #[test]
    fn stretch_to_left_monitor() {
        let p = plan(DESKTOP, LEFT, &WACOM_ONE_M, false, true);
        assert_eq!(p.ctm, [0.5, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
        assert_eq!(p.area, Some([0, 0, 21600, 13500]));
    }

    #[test]
    fn stretch_to_right_monitor() {
        let p = plan(DESKTOP, RIGHT, &WACOM_ONE_M, false, false);
        assert_eq!(p.ctm, [0.5, 0.0, 0.5, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
        assert_eq!(p.area, None);
    }

    #[test]
    fn keep_aspect_crops_tablet_height() {
        // 16:10 tablet on a 16:9 screen: tablet is "taller", so lose some height.
        let p = plan(DESKTOP, LEFT, &WACOM_ONE_M, true, true);
        assert_eq!(p.area, Some([0, 675, 21600, 12825]));
        assert_eq!(p.ctm[0], 0.5); // whole monitor still reachable
    }

    #[test]
    fn keep_aspect_crops_tablet_width_on_tall_screen() {
        let tall = Rect { x: 0.0, y: 0.0, w: 1080.0, h: 1920.0 };
        let p = plan(tall, tall, &WACOM_ONE_M, true, true);
        let [x0, y0, x1, y1] = p.area.unwrap();
        assert_eq!((y0, y1), (0, 13500));
        let ratio = (x1 - x0) as f64 / 13500.0;
        assert!((ratio - 1080.0 / 1920.0).abs() < 0.001, "{ratio}");
    }

    #[test]
    fn keep_aspect_without_crop_letterboxes_screen() {
        let p = plan(DESKTOP, LEFT, &WACOM_ONE_M, true, false);
        // Used width = 2304 * 1.6 = 3686.4 px, centred in 4096 px.
        assert!((p.ctm[0] as f64 - 3686.4 / 8192.0).abs() < 1e-6);
        assert!((p.ctm[2] as f64 - 204.8 / 8192.0).abs() < 1e-6);
        assert_eq!(p.area, None);
    }
}
