//! The window: pick a tablet, click a monitor (or "All monitors"), Apply.

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Sense, Stroke, StrokeKind, Vec2};

use crate::actions;
use crate::backend::{self, Backend, Monitor, MonitorMark, Tablet};
use crate::config::{self, Config, Target};
use crate::icon;
use crate::mapping::Rect;

/// Accent colour for the selected monitor(s).
const ACCENT: Color32 = Color32::from_rgb(0x3d, 0x5a, 0xfe);
/// Tallest the monitor layout drawing may be, in points.
const LAYOUT_MAX_H: f32 = 180.0;
/// Window icon size, in pixels.
const ICON_SIZE: u32 = 128;

/// What the pointer is over this frame, to mark on the real screens.
#[derive(Clone, Copy, PartialEq)]
enum Hover {
    /// One monitor, by index in `App::monitors`.
    Monitor(usize),
    /// The "All monitors" choice.
    All,
}

/// Message shown at the bottom of the window.
struct Status {
    /// The text.
    text: String,
    /// Whether to show it as an error (red).
    is_error: bool,
}

pub struct App {
    /// Connection to the display system; `None` if it could not be opened.
    backend: Option<Box<dyn Backend>>,
    /// Tablets found at the last refresh.
    tablets: Vec<Tablet>,
    /// Monitors found at the last refresh, left to right.
    monitors: Vec<Monitor>,
    /// Size of the whole desktop at the last refresh.
    desktop: Rect,
    /// Current choices (saved on Apply).
    cfg: Config,
    /// Whether "re-apply at login" is on.
    autostart: bool,
    /// Bottom-line message.
    status: Status,
}

pub fn run() -> Result<(), String> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Tablet Mapper")
            .with_app_id("tablet-mapper")
            .with_inner_size([560.0, 460.0])
            .with_min_inner_size([420.0, 380.0])
            .with_icon(egui::IconData { rgba: icon::rgba(ICON_SIZE), width: ICON_SIZE, height: ICON_SIZE }),
        ..Default::default()
    };
    eframe::run_native("Tablet Mapper", options, Box::new(|_cc| Ok(Box::new(App::new())))).map_err(|e| e.to_string())
}

impl App {
    fn new() -> Self {
        let mut app = Self {
            backend: None,
            tablets: Vec::new(),
            monitors: Vec::new(),
            desktop: Rect { x: 0.0, y: 0.0, w: 1.0, h: 1.0 },
            cfg: Config::load(),
            autostart: config::autostart_enabled(),
            status: Status { text: String::new(), is_error: false },
        };
        match backend::open() {
            Ok(b) => {
                app.backend = Some(b);
                app.refresh();
            }
            Err(e) => app.set_error(e),
        }
        app
    }

    fn set_info(&mut self, text: impl Into<String>) {
        self.status = Status { text: text.into(), is_error: false };
    }

    fn set_error(&mut self, text: impl Into<String>) {
        self.status = Status { text: text.into(), is_error: true };
    }

    /// Re-detect tablets and monitors.
    fn refresh(&mut self) {
        let Some(b) = &self.backend else { return };
        let found = (|| Ok::<_, String>((b.tablets()?, b.monitors()?, b.desktop()?)))();
        match found {
            Ok((tablets, monitors, desktop)) => {
                self.tablets = tablets;
                self.monitors = monitors;
                self.desktop = desktop;
                // Forget a saved monitor that is no longer connected.
                if let Target::Monitor(name) = &self.cfg.target {
                    if !self.monitors.iter().any(|m| &m.name == name) {
                        self.cfg.target = Target::All;
                    }
                }
                if self.cfg.tablet.as_ref().is_none_or(|n| !self.tablets.iter().any(|t| &t.name == n)) {
                    self.cfg.tablet = self.tablets.first().map(|t| t.name.clone());
                }
                match self.tablets.len() {
                    0 => self.set_error("No pen tablet found. Plug it in and press Refresh."),
                    n => self.set_info(format!(
                        "Found {n} tablet{} and {} monitor{}.",
                        if n == 1 { "" } else { "s" },
                        self.monitors.len(),
                        if self.monitors.len() == 1 { "" } else { "s" }
                    )),
                }
            }
            Err(e) => self.set_error(e),
        }
    }

    fn apply(&mut self) {
        let Some(b) = &self.backend else { return };
        let result = actions::apply(b.as_ref(), &self.cfg).and_then(|msg| self.cfg.save().map(|_| msg));
        match result {
            Ok(msg) => self.set_info(format!("✔ {msg}.")),
            Err(e) => self.set_error(e),
        }
    }

    /// Draw the monitors to scale; clicking one selects it.
    /// Returns the index of the monitor under the pointer.
    fn monitor_layout(&mut self, ui: &mut egui::Ui) -> Option<usize> {
        let avail = ui.available_width();
        let scale = (avail / self.desktop.w as f32).min(LAYOUT_MAX_H / self.desktop.h as f32);
        let size = Vec2::new(avail, self.desktop.h as f32 * scale);
        let (response, painter) = ui.allocate_painter(size, Sense::click());
        // Centre the drawing horizontally.
        let origin = response.rect.min + Vec2::new((avail - self.desktop.w as f32 * scale) / 2.0, 0.0);
        let to_screen = |r: &Rect| {
            egui::Rect::from_min_size(
                origin + Vec2::new(r.x as f32, r.y as f32) * scale,
                Vec2::new(r.w as f32, r.h as f32) * scale,
            )
            .shrink(3.0)
        };

        let visuals = ui.visuals().clone();
        let mut clicked = None;
        let mut hovered_index = None;
        for (i, m) in self.monitors.iter().enumerate() {
            let rect = to_screen(&m.rect);
            let selected = match &self.cfg.target {
                Target::All => true,
                Target::Monitor(name) => name == &m.name,
            };
            let hovered = response.hover_pos().is_some_and(|p| rect.contains(p));
            if hovered {
                hovered_index = Some(i);
            }
            let fill = match (selected, hovered) {
                (true, _) => ACCENT,
                (false, true) => visuals.widgets.hovered.bg_fill,
                (false, false) => visuals.widgets.inactive.bg_fill,
            };
            let text = if selected { Color32::WHITE } else { visuals.text_color() };
            painter.rect_filled(rect, CornerRadius::same(6), fill);
            painter.rect_stroke(
                rect,
                CornerRadius::same(6),
                Stroke::new(1.0, visuals.widgets.noninteractive.fg_stroke.color),
                StrokeKind::Inside,
            );
            painter.text(
                rect.left_top() + Vec2::new(10.0, 8.0),
                Align2::LEFT_TOP,
                "🖥",
                FontId::proportional(16.0),
                text,
            );
            painter.text(
                rect.center() - Vec2::new(0.0, 14.0),
                Align2::CENTER_CENTER,
                format!("{}", i + 1),
                FontId::proportional(26.0),
                text,
            );
            let primary = if m.primary { " ★" } else { "" };
            let small = FontId::proportional(13.0);
            painter.text(
                rect.center() + Vec2::new(0.0, 12.0),
                Align2::CENTER_CENTER,
                format!("{}{primary}", m.name),
                small.clone(),
                text,
            );
            painter.text(
                rect.center() + Vec2::new(0.0, 28.0),
                Align2::CENTER_CENTER,
                format!("{}×{}", m.rect.w, m.rect.h),
                small,
                text,
            );
            if response.clicked() && response.interact_pointer_pos().is_some_and(|p| rect.contains(p)) {
                clicked = Some(m.name.clone());
            }
        }
        if let Some(name) = clicked {
            self.cfg.target = Target::Monitor(name);
        }
        if let Some(i) = hovered_index {
            let m = &self.monitors[i];
            response.on_hover_ui_at_pointer(|ui| {
                ui.strong(format!("🖥 Monitor {} · {}", i + 1, m.name));
                ui.label(format!(
                    "{}×{} at {}, {}{}",
                    m.rect.w,
                    m.rect.h,
                    m.rect.x,
                    m.rect.y,
                    if m.primary { " · primary" } else { "" }
                ));
                ui.weak("Marked on the real screen. Click to select.");
            });
        }
        hovered_index
    }

    /// Mark the hovered monitor(s) on the real screens; clear when nothing is hovered.
    fn show_hover(&mut self, hover: Option<Hover>) {
        let Some(b) = &self.backend else { return };
        let marks = match hover {
            None => Vec::new(),
            Some(Hover::All) => MonitorMark::all(&self.monitors),
            Some(Hover::Monitor(i)) => MonitorMark::all(&self.monitors).into_iter().skip(i).take(1).collect(),
        };
        b.highlight(&marks);
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.add_space(4.0);
            let color = if self.status.is_error { ui.visuals().error_fg_color } else { ui.visuals().text_color() };
            ui.colored_label(color, &self.status.text);
            ui.add_space(4.0);
        });

        let mut hover = None;
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;

            if backend::is_wayland_session() {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    "⚠ This is a Wayland session. Mapping currently works only on X11 \
                     (choose \"Ubuntu on Xorg\" at the login screen). Wayland support is planned.",
                );
            }

            // Tablet picker.
            ui.horizontal(|ui| {
                ui.label("✏ Tablet:");
                let current = self.cfg.tablet.clone().unwrap_or_else(|| "(none found)".into());
                egui::ComboBox::from_id_salt("tablet").width(300.0).selected_text(current).show_ui(ui, |ui| {
                    for t in &self.tablets {
                        ui.selectable_value(&mut self.cfg.tablet, Some(t.name.clone()), &t.name)
                            .on_hover_text(t.devices.iter().map(|d| d.name.as_str()).collect::<Vec<_>>().join("\n"));
                    }
                });
                if ui.button("⟳ Refresh").clicked() {
                    self.refresh();
                }
            });

            ui.separator();
            ui.label("Click a monitor, or choose below:");
            if !self.monitors.is_empty() {
                hover = self.monitor_layout(ui).map(Hover::Monitor);
            }

            // Same choice as radio buttons.
            ui.horizontal_wrapped(|ui| {
                if ui.radio_value(&mut self.cfg.target, Target::All, "All monitors").hovered() {
                    hover = Some(Hover::All);
                }
                for (i, m) in self.monitors.iter().enumerate() {
                    let label = format!("{}: {}", i + 1, m.name);
                    if ui.radio_value(&mut self.cfg.target, Target::Monitor(m.name.clone()), label).hovered() {
                        hover = Some(Hover::Monitor(i));
                    }
                }
            });

            ui.checkbox(&mut self.cfg.keep_aspect, "Keep tablet aspect ratio (no stretching)").on_hover_text(
                "Circles stay round. A thin strip of the tablet goes unused so its shape matches the screen.",
            );

            let before = self.autostart;
            ui.checkbox(&mut self.autostart, "Re-apply my mapping when I log in");
            if self.autostart != before {
                match config::set_autostart(self.autostart) {
                    Ok(()) => self.set_info(if self.autostart {
                        "Will re-apply at login."
                    } else {
                        "Login re-apply turned off."
                    }),
                    Err(e) => {
                        self.autostart = before;
                        self.set_error(e);
                    }
                }
            }

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("🔍 Identify screens").clicked() {
                    if let Some(b) = &self.backend {
                        let _ = b.identify(&self.monitors);
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let can_apply = self.backend.is_some() && !self.tablets.is_empty();
                    let apply = egui::Button::new(egui::RichText::new("  ✔ Apply  ").strong().color(Color32::WHITE))
                        .fill(ACCENT);
                    if ui.add_enabled(can_apply, apply).clicked() {
                        self.apply();
                    }
                });
            });
        });
        self.show_hover(hover);
    }
}
