//! Operations shared by the GUI and the command line.

use crate::backend::{Backend, Monitor, Result, Tablet};
use crate::config::{Config, Target};
use crate::mapping::Rect;

/// Where a tablet currently points, in words the user knows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MappedTo {
    /// The whole desktop.
    All,
    /// One monitor, by index in the monitor list.
    Monitor(usize),
    /// Some other area (set by another tool, or rotated).
    Custom,
    /// Could not be read.
    Unknown,
}

/// Name the area a tablet points at. A region inside one monitor counts as
/// that monitor (it may be letterboxed by "keep aspect ratio").
pub fn describe_mapping(region: Option<Rect>, desktop: Rect, monitors: &[Monitor]) -> MappedTo {
    const SLACK: f64 = 2.0; // pixels of rounding error to allow
    let Some(r) = region else { return MappedTo::Unknown };
    let inside = |m: &Rect| {
        r.x >= m.x - SLACK && r.y >= m.y - SLACK && r.x + r.w <= m.x + m.w + SLACK && r.y + r.h <= m.y + m.h + SLACK
    };
    let fills = |m: &Rect, share: f64| r.w >= m.w * share - SLACK || r.h >= m.h * share - SLACK;
    if let Some(i) = monitors.iter().position(|m| inside(&m.rect) && fills(&m.rect, 0.5)) {
        return MappedTo::Monitor(i);
    }
    if inside(&desktop) && fills(&desktop, 0.9) {
        return MappedTo::All;
    }
    MappedTo::Custom
}

/// Words for a mapping, e.g. "Monitor 2 · HDMI-0".
pub fn mapping_label(mapped: MappedTo, monitors: &[Monitor]) -> String {
    match mapped {
        MappedTo::All => "All monitors".into(),
        MappedTo::Monitor(i) => monitors.get(i).map_or("Monitor".into(), |m| format!("Monitor {} · {}", i + 1, m.name)),
        MappedTo::Custom => "Custom area".into(),
        MappedTo::Unknown => "Unknown".into(),
    }
}

/// Pick the tablet by name, or the first one when no name is given.
pub fn find_tablet<'a>(tablets: &'a [Tablet], name: Option<&str>) -> Result<&'a Tablet> {
    match name {
        _ if tablets.is_empty() => Err("No pen tablet found. Is it plugged in?".into()),
        Some(n) => tablets
            .iter()
            .find(|t| t.name == n)
            .or_else(|| tablets.iter().find(|t| t.name.to_lowercase().contains(&n.to_lowercase())))
            .ok_or_else(|| format!("Tablet \"{n}\" not found")),
        None => Ok(&tablets[0]),
    }
}

/// Turn "all" / a monitor name / a 1-based monitor number into a target.
pub fn parse_target(text: &str, monitors: &[Monitor]) -> Result<Target> {
    if text.eq_ignore_ascii_case("all") {
        return Ok(Target::All);
    }
    if let Ok(n) = text.parse::<usize>() {
        return monitors
            .get(n.wrapping_sub(1))
            .map(|m| Target::Monitor(m.name.clone()))
            .ok_or_else(|| format!("There is no monitor {n} (found {})", monitors.len()));
    }
    monitors
        .iter()
        .find(|m| m.name.eq_ignore_ascii_case(text))
        .map(|m| Target::Monitor(m.name.clone()))
        .ok_or_else(|| format!("Monitor \"{text}\" not found"))
}

fn target_rect(backend: &dyn Backend, monitors: &[Monitor], target: &Target) -> Result<Rect> {
    match target {
        Target::All => backend.desktop(),
        Target::Monitor(name) => monitors
            .iter()
            .find(|m| &m.name == name)
            .map(|m| m.rect)
            .ok_or_else(|| format!("Monitor \"{name}\" is not connected")),
    }
}

/// Apply `cfg.target` to `cfg.tablet` and return a short message saying what was done.
pub fn apply(backend: &dyn Backend, cfg: &Config) -> Result<String> {
    let tablets = backend.tablets()?;
    let tablet = find_tablet(&tablets, cfg.tablet.as_deref())?;
    apply_one(backend, tablet, &cfg.target, cfg.keep_aspect)
}

/// Re-apply every connected tablet's remembered target (used at login).
/// Older settings files without per-tablet memory apply the single saved choice.
pub fn apply_saved(backend: &dyn Backend, cfg: &Config) -> Result<Vec<Result<String>>> {
    if cfg.targets.is_empty() {
        return Ok(vec![apply(backend, cfg)]);
    }
    let tablets = backend.tablets()?;
    let results: Vec<Result<String>> = tablets
        .iter()
        .filter_map(|t| cfg.targets.get(&t.name).map(|target| apply_one(backend, t, target, cfg.keep_aspect)))
        .collect();
    if results.is_empty() {
        return Err("None of the remembered tablets is connected.".into());
    }
    Ok(results)
}

fn apply_one(backend: &dyn Backend, tablet: &Tablet, target: &Target, keep_aspect: bool) -> Result<String> {
    let monitors = backend.monitors()?;
    let rect = target_rect(backend, &monitors, target)?;
    backend.map_tablet(tablet, rect, keep_aspect)?;
    let where_ = match target {
        Target::All => "all monitors".to_string(),
        Target::Monitor(name) => name.clone(),
    };
    Ok(format!("{} mapped to {where_}", tablet.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitors() -> Vec<Monitor> {
        let m = |name: &str, x: f64| Monitor {
            name: name.into(),
            rect: Rect { x, y: 0.0, w: 4096.0, h: 2304.0 },
            primary: x == 0.0,
        };
        vec![m("DP-4", 0.0), m("HDMI-0", 4096.0)]
    }
    const DESKTOP: Rect = Rect { x: 0.0, y: 0.0, w: 8192.0, h: 2304.0 };

    #[test]
    fn whole_desktop_is_all() {
        assert_eq!(describe_mapping(Some(DESKTOP), DESKTOP, &monitors()), MappedTo::All);
    }

    #[test]
    fn exact_monitor() {
        let r = Rect { x: 4096.0, y: 0.0, w: 4096.0, h: 2304.0 };
        assert_eq!(describe_mapping(Some(r), DESKTOP, &monitors()), MappedTo::Monitor(1));
    }

    #[test]
    fn letterboxed_monitor_still_counts() {
        // "Keep aspect ratio" without area cropping: 16:10 inside 16:9.
        let r = Rect { x: 204.8, y: 0.0, w: 3686.4, h: 2304.0 };
        assert_eq!(describe_mapping(Some(r), DESKTOP, &monitors()), MappedTo::Monitor(0));
    }

    #[test]
    fn odd_area_is_custom() {
        let r = Rect { x: 3000.0, y: 0.0, w: 2000.0, h: 1000.0 };
        assert_eq!(describe_mapping(Some(r), DESKTOP, &monitors()), MappedTo::Custom);
        assert_eq!(describe_mapping(None, DESKTOP, &monitors()), MappedTo::Unknown);
    }

    #[test]
    fn labels() {
        assert_eq!(mapping_label(MappedTo::Monitor(1), &monitors()), "Monitor 2 · HDMI-0");
        assert_eq!(mapping_label(MappedTo::All, &monitors()), "All monitors");
    }
}
