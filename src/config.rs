//! Saved settings (~/.config/tablet-mapper/config.json) and login autostart.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::theme::{Accent, ThemeChoice};

/// Where the tablet should point.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "name", rename_all = "snake_case")]
pub enum Target {
    /// The whole desktop, across every monitor.
    All,
    /// One monitor, by connector name (e.g. "DP-4").
    Monitor(String),
}

/// Everything remembered between runs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Tablet to map, by display name. `None` = the first tablet found.
    pub tablet: Option<String>,
    /// Where to map it.
    pub target: Target,
    /// Avoid stretching: keep the tablet's shape matching the screen's.
    pub keep_aspect: bool,
    /// Light, dark, or follow the desktop.
    pub theme: ThemeChoice,
    /// Accent colour for the window and the on-screen markers.
    pub accent: Accent,
}

impl Default for Config {
    fn default() -> Self {
        Self { tablet: None, target: Target::All, keep_aspect: true, theme: ThemeChoice::System, accent: Accent::Sage }
    }
}

const APP: &str = "tablet-mapper";

fn config_home() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"))
}

fn config_path() -> PathBuf {
    config_home().join(APP).join("config.json")
}

fn autostart_path() -> PathBuf {
    config_home().join("autostart").join(format!("{APP}.desktop"))
}

impl Config {
    /// Load saved settings; missing or unreadable files give the defaults.
    pub fn load() -> Self {
        fs::read_to_string(config_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    /// Save only the look (theme, accent), keeping the saved mapping as it is
    /// on disk: unapplied monitor choices in the window must not leak into it.
    pub fn save_appearance(&self) -> Result<(), String> {
        Config { theme: self.theme, accent: self.accent, ..Config::load() }.save()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = config_path();
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(&path, json).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// Is "re-apply my mapping at login" switched on?
pub fn autostart_enabled() -> bool {
    autostart_path().exists()
}

/// Switch "re-apply my mapping at login" on or off.
pub fn set_autostart(on: bool) -> Result<(), String> {
    let path = autostart_path();
    if !on {
        return match fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {e}", path.display())),
            _ => Ok(()),
        };
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let entry = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Tablet Mapper (apply saved mapping)\n\
         Exec=\"{}\" --apply-saved\n\
         NoDisplay=true\n\
         X-GNOME-Autostart-Delay=3\n",
        exe.display()
    );
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    fs::write(&path, entry).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_round_trips_through_json() {
        let c = Config {
            tablet: Some("Wacom One".into()),
            target: Target::Monitor("DP-4".into()),
            keep_aspect: false,
            theme: ThemeChoice::Dark,
            accent: Accent::Dusk,
        };
        let json = serde_json::to_string(&c).unwrap();
        assert_eq!(serde_json::from_str::<Config>(&json).unwrap(), c);
    }

    #[test]
    fn partial_config_uses_defaults() {
        let c: Config = serde_json::from_str(r#"{"target":{"kind":"all"}}"#).unwrap();
        assert_eq!(c, Config::default());
    }
}
