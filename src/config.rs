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

fn env_path(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn home() -> PathBuf {
    env_path("HOME").or_else(|| env_path("USERPROFILE")).unwrap_or_default()
}

/// Folder for settings: ~/.config (Linux), %APPDATA% (Windows),
/// ~/Library/Application Support (macOS).
fn config_home() -> PathBuf {
    if cfg!(windows) {
        env_path("APPDATA").unwrap_or_else(|| home().join("AppData").join("Roaming"))
    } else if cfg!(target_os = "macos") {
        home().join("Library").join("Application Support")
    } else {
        env_path("XDG_CONFIG_HOME").unwrap_or_else(|| home().join(".config"))
    }
}

fn config_path() -> PathBuf {
    config_home().join(APP).join("config.json")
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
    autostart::enabled()
}

/// Switch "re-apply my mapping at login" on or off.
pub fn set_autostart(on: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if on { autostart::enable(&exe) } else { autostart::disable() }
}

#[cfg_attr(windows, allow(dead_code))]
fn write_file(path: &std::path::Path, text: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg_attr(windows, allow(dead_code))]
fn remove_file(path: &std::path::Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {e}", path.display())),
        _ => Ok(()),
    }
}

/// Linux: an XDG autostart entry (~/.config/autostart).
#[cfg(not(any(windows, target_os = "macos")))]
mod autostart {
    use super::*;

    fn path() -> PathBuf {
        config_home().join("autostart").join(format!("{APP}.desktop"))
    }

    pub fn enabled() -> bool {
        path().exists()
    }

    pub fn enable(exe: &std::path::Path) -> Result<(), String> {
        let entry = format!(
            "[Desktop Entry]\n\
             Type=Application\n\
             Name=Tablet Mapper (apply saved mapping)\n\
             Exec=\"{}\" --apply-saved\n\
             NoDisplay=true\n\
             X-GNOME-Autostart-Delay=3\n",
            exe.display()
        );
        write_file(&path(), &entry)
    }

    pub fn disable() -> Result<(), String> {
        remove_file(&path())
    }
}

/// macOS: a LaunchAgent (~/Library/LaunchAgents) that runs once at login.
#[cfg(target_os = "macos")]
mod autostart {
    use super::*;

    const LABEL: &str = "io.github.saurhkumar.tablet-mapper";

    fn path() -> PathBuf {
        home().join("Library").join("LaunchAgents").join(format!("{LABEL}.plist"))
    }

    pub fn enabled() -> bool {
        path().exists()
    }

    pub fn enable(exe: &std::path::Path) -> Result<(), String> {
        let escape = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let plist = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>{LABEL}</string>
  <key>ProgramArguments</key>
  <array><string>{}</string><string>--apply-saved</string></array>
  <key>RunAtLoad</key><true/>
</dict>
</plist>
"#,
            escape(&exe.display().to_string())
        );
        write_file(&path(), &plist)
    }

    pub fn disable() -> Result<(), String> {
        remove_file(&path())
    }
}

/// Windows: the per-user "Run" registry entry, set with Windows' own reg.exe
/// (fixed arguments plus our own program path).
#[cfg(windows)]
mod autostart {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE: &str = "TabletMapper";
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    fn reg(args: &[&str]) -> Result<bool, String> {
        let status = Command::new("reg")
            .args(args)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("reg.exe: {e}"))?
            .status;
        Ok(status.success())
    }

    pub fn enabled() -> bool {
        reg(&["query", KEY, "/v", VALUE]).unwrap_or(false)
    }

    pub fn enable(exe: &std::path::Path) -> Result<(), String> {
        let command = format!("\"{}\" --apply-saved", exe.display());
        match reg(&["add", KEY, "/v", VALUE, "/t", "REG_SZ", "/d", &command, "/f"])? {
            true => Ok(()),
            false => Err("Could not add the login entry (reg add failed).".into()),
        }
    }

    pub fn disable() -> Result<(), String> {
        if enabled() && !reg(&["delete", KEY, "/v", VALUE, "/f"])? {
            return Err("Could not remove the login entry (reg delete failed).".into());
        }
        Ok(())
    }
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
