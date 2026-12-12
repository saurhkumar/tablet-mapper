//! Operations shared by the GUI and the command line.

use crate::backend::{Backend, Monitor, Result, Tablet};
use crate::config::{Config, Target};
use crate::mapping::Rect;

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

/// Apply `cfg` and return a short message saying what was done.
pub fn apply(backend: &dyn Backend, cfg: &Config) -> Result<String> {
    let tablets = backend.tablets()?;
    let tablet = find_tablet(&tablets, cfg.tablet.as_deref())?;
    let monitors = backend.monitors()?;
    let rect = target_rect(backend, &monitors, &cfg.target)?;
    backend.map_tablet(tablet, rect, cfg.keep_aspect)?;
    let where_ = match &cfg.target {
        Target::All => "all monitors".to_string(),
        Target::Monitor(name) => name.clone(),
    };
    Ok(format!("{} mapped to {where_}", tablet.name))
}
