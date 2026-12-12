//! Tablet Mapper: map a pen tablet to one monitor, or all of them.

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

fn warn_if_wayland() {
    if backend::is_wayland_session() {
        eprintln!("warning: Wayland session detected; mapping currently only works on X11.");
    }
}

fn list() -> Result<(), String> {
    warn_if_wayland();
    let b = backend::open()?;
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
    warn_if_wayland();
    let b = backend::open()?;
    println!("{}", actions::apply(b.as_ref(), &Config::load())?);
    Ok(())
}

fn map(args: &[String]) -> Result<(), String> {
    warn_if_wayland();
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
    cfg.target = actions::parse_target(&target, &b.monitors()?)?;
    // Store the exact tablet name, so --apply-saved finds it again.
    let tablets = b.tablets()?;
    cfg.tablet = Some(actions::find_tablet(&tablets, cfg.tablet.as_deref())?.name.clone());
    println!("{}", actions::apply(b.as_ref(), &cfg)?);
    cfg.save()
}
