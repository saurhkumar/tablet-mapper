//! Tablet Mapper: map a pen tablet to one monitor, or all of them.

// Windows: a window app, so no console window opens next to it.
// Command-line use re-attaches to the calling console (see `attach_console`).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod actions;
mod backend;
mod config;
mod gui;
mod icon;
mod mapping;
mod theme;

use std::process::ExitCode;

use config::Config;

const HELP: &str = "\
Tablet Mapper: map your pen tablet to one monitor, or all of them.

Usage:
  tablet-mapper                      Open the window
  tablet-mapper --list               List tablets and monitors
  tablet-mapper --map <TARGET>       Map the tablet and remember the choice
        TARGET is `all`, a monitor name (e.g. HDMI-0) or number (e.g. 2)
        --tablet <NAME>              Which tablet (default: the first one)
        --stretch                    Fill the target exactly (may distort shapes)
  tablet-mapper --identify           Show each monitor's number on screen
  tablet-mapper --apply-saved        Re-apply the remembered mapping (used at login)
  tablet-mapper --help | --version
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        attach_console();
    }
    let result = match args.first().map(String::as_str) {
        None => gui::run(),
        Some("-h" | "--help") => {
            print!("{HELP}");
            Ok(())
        }
        Some("-V" | "--version") => {
            println!("tablet-mapper {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some("--list") => list(),
        Some("--apply-saved") => apply_saved(),
        Some("--identify") => identify(),
        Some("--map") => map(&args[1..]),
        Some(other) => Err(format!("Unknown option {other}\n\n{HELP}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("tablet-mapper: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Windows: print to the console the command was typed in.
#[cfg(windows)]
fn attach_console() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    // SAFETY: plain Win32 call with a constant argument; failure (no parent
    // console) is harmless and simply means output goes nowhere.
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
fn attach_console() {}

fn warn_if_wayland(b: &dyn backend::Backend) {
    if backend::is_wayland_session() && b.name() == "X11" {
        eprintln!(
            "warning: Wayland session: X11 mapping has no effect here. Install OpenTabletDriver, or log in with Xorg."
        );
    }
}

fn list() -> Result<(), String> {
    let b = backend::open()?;
    warn_if_wayland(b.as_ref());
    let tablets = b.tablets()?;
    println!("Tablets:");
    if tablets.is_empty() {
        println!("  (none found)");
    }
    for t in &tablets {
        println!("  {}", t.name);
        for d in &t.devices {
            let crop = if d.can_crop { ", can crop area" } else { "" };
            println!("    - {} (id {}{crop})", d.name, d.id);
        }
    }
    println!("Monitors:");
    for (i, m) in b.monitors()?.iter().enumerate() {
        let r = m.rect;
        let primary = if m.primary { " (primary)" } else { "" };
        println!("  {}: {} {}x{} at {},{}{primary}", i + 1, m.name, r.w, r.h, r.x, r.y);
    }
    Ok(())
}

fn identify() -> Result<(), String> {
    let b = backend::open()?;
    let monitors = b.monitors()?;
    for (i, m) in monitors.iter().enumerate() {
        println!("{}: {}", i + 1, m.name);
    }
    let marks = backend::MonitorMark::all(&monitors, Config::load().accent.marker_rgb());
    b.identify(&marks).join().map_err(|_| "identify failed".to_string())
}

fn apply_saved() -> Result<(), String> {
    let b = backend::open()?;
    warn_if_wayland(b.as_ref());
    let mut failed = false;
    for result in actions::apply_saved(b.as_ref(), &Config::load())? {
        match result {
            Ok(msg) => println!("{msg}"),
            Err(e) => {
                eprintln!("tablet-mapper: {e}");
                failed = true;
            }
        }
    }
    if failed { Err("some tablets could not be mapped".into()) } else { Ok(()) }
}

fn map(args: &[String]) -> Result<(), String> {
    let mut target = None;
    let mut cfg = Config::load();
    cfg.keep_aspect = true;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--tablet" => cfg.tablet = Some(it.next().ok_or("--tablet needs a name")?.clone()),
            "--stretch" => cfg.keep_aspect = false,
            t if target.is_none() && !t.starts_with("--") => target = Some(t.to_string()),
            other => return Err(format!("Unexpected argument {other}")),
        }
    }
    let target = target.ok_or("--map needs a target: all, a monitor name, or a number")?;
    let b = backend::open()?;
    warn_if_wayland(b.as_ref());
    let target = actions::parse_target(&target, &b.monitors()?)?;
    // Store the exact tablet name, so --apply-saved finds it again.
    let tablets = b.tablets()?;
    let name = actions::find_tablet(&tablets, cfg.tablet.as_deref())?.name.clone();
    cfg.tablet = Some(name.clone());
    cfg.target = target.clone();
    println!("{}", actions::apply(b.as_ref(), &cfg)?);
    cfg.remember(&name, target);
    cfg.save()
}
