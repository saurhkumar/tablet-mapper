//! The window: pick a tablet, click a monitor (or "All monitors"), Apply.

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Sense, Stroke, StrokeKind, Vec2};

use std::time::{Duration, Instant};

use crate::actions::{self, MappedTo};
use crate::backend::{self, Backend, Monitor, MonitorMark, Tablet};
use crate::config::{self, Config, Target};
use crate::icon;
use crate::mapping::Rect;
use crate::theme::{self, Accent, ThemeChoice};

/// How often to re-check the desktop's light/dark setting in "System" mode.
const THEME_RECHECK: Duration = Duration::from_secs(3);
/// How often to look for tablets / monitors being plugged in or out.
const RESCAN: Duration = Duration::from_secs(2);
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
    /// Where each tablet in `tablets` points right now (same order).
    mapped: Vec<MappedTo>,
    /// When tablets and monitors were last scanned.
    scanned_at: Instant,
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
    /// Look currently applied to the window.
    look: Look,
}

/// The resolved look of the window.
#[derive(Clone, Copy, PartialEq)]
struct Look {
    /// Dark (true) or light (false), after resolving "System".
    dark: bool,
    /// Accent colour.
    accent: Accent,
    /// Whether these visuals have been handed to egui yet.
    applied: bool,
    /// When the desktop's light/dark setting was last read.
    checked_at: Option<Instant>,
}

pub fn run() -> Result<(), String> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Tablet Mapper")
            .with_app_id("tablet-mapper")
            .with_inner_size([580.0, 700.0])
            .with_min_inner_size([440.0, 420.0])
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
            mapped: Vec::new(),
            scanned_at: Instant::now(),
            monitors: Vec::new(),
            desktop: Rect { x: 0.0, y: 0.0, w: 1.0, h: 1.0 },
            cfg: Config::load(),
            autostart: config::autostart_enabled(),
            status: Status { text: String::new(), is_error: false },
            look: Look { dark: true, accent: Accent::Sage, applied: false, checked_at: None },
        };
        match backend::open() {
            Ok(b) => {
                app.backend = Some(b);
                app.refresh(true);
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

    /// Re-detect tablets and monitors. With `announce`, always report what was
    /// found; otherwise only report plug / unplug changes.
    fn refresh(&mut self, announce: bool) {
        self.scanned_at = Instant::now();
        let Some(b) = &self.backend else { return };
        let found = (|| Ok::<_, String>((b.tablets()?, b.monitors()?, b.desktop()?)))();
        let (tablets, monitors, desktop) = match found {
            Ok(f) => f,
            Err(e) => return self.set_error(e),
        };
        let mapped =
            tablets.iter().map(|t| actions::describe_mapping(b.mapped_region(t), desktop, &monitors)).collect();
        let names = |ts: &[Tablet]| ts.iter().map(|t| t.name.clone()).collect::<Vec<_>>();
        let (old, new) = (names(&self.tablets), names(&tablets));
        let added: Vec<&String> = new.iter().filter(|n| !old.contains(n)).collect();
        let removed: Vec<&String> = old.iter().filter(|n| !new.contains(n)).collect();
        let message = if announce {
            Some(match tablets.len() {
                0 => "No pen tablet found yet. Plug one in.".to_string(),
                n => format!(
                    "Found {n} tablet{} and {} monitor{}.",
                    if n == 1 { "" } else { "s" },
                    monitors.len(),
                    if monitors.len() == 1 { "" } else { "s" }
                ),
            })
        } else if !added.is_empty() {
            Some(format!("🔌 Connected: {}", join(&added)))
        } else if !removed.is_empty() {
            Some(format!("Disconnected: {}", join(&removed)))
        } else if monitors != self.monitors {
            Some("🖥 Monitor layout changed.".to_string())
        } else {
            None
        };

        self.tablets = tablets;
        self.mapped = mapped;
        self.monitors = monitors;
        self.desktop = desktop;
        // Forget a saved monitor that is no longer connected.
        if let Target::Monitor(name) = &self.cfg.target
            && !self.monitors.iter().any(|m| &m.name == name)
        {
            self.cfg.target = Target::All;
        }
        if self.cfg.tablet.as_ref().is_none_or(|n| !self.tablets.iter().any(|t| &t.name == n)) {
            self.cfg.tablet = self.tablets.first().map(|t| t.name.clone());
        }
        if let Some(m) = message {
            self.set_info(m);
        }
    }

    fn apply(&mut self) {
        let Some(b) = &self.backend else { return };
        let result = actions::apply(b.as_ref(), &self.cfg).and_then(|msg| self.cfg.save().map(|_| msg));
        match result {
            Ok(msg) => self.set_info(format!("✔ {msg}.")),
            Err(e) => self.set_error(e),
        }
        self.refresh(false); // show the new "Now:" state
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
        let accent = self.accent();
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
                (true, _) => accent,
                (false, true) => visuals.widgets.hovered.bg_fill,
                (false, false) => visuals.widgets.inactive.bg_fill,
            };
            let text = if selected { theme::text_on(accent) } else { visuals.text_color() };
            painter.rect_filled(rect, CornerRadius::same(6), fill);
            painter.rect_stroke(
                rect,
                CornerRadius::same(6),
                Stroke::new(1.0_f32, visuals.widgets.noninteractive.bg_stroke.color),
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
            let marks = self.backend.as_ref().is_some_and(|b| b.can_mark_screens());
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
                ui.weak(if marks { "Marked on the real screen. Click to select." } else { "Click to select." });
            });
        }
        hovered_index
    }

    /// The discovered tablets as cards; click one to configure it.
    fn tablet_list(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.strong(format!("Tablets ({} found)", self.tablets.len()));
            if self.backend.as_ref().is_some_and(|b| b.cheap_scan()) {
                ui.weak("· plug in or out any time, the list updates itself");
            } else {
                ui.weak("· press Refresh after plugging a tablet in");
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("⟳ Refresh").clicked() {
                    self.refresh(true);
                }
            });
        });
        if self.tablets.is_empty() {
            egui::Frame::new()
                .stroke(Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.bg_stroke.color))
                .corner_radius(8)
                .inner_margin(egui::Margin::symmetric(12, 14))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        tablet_glyph(ui, ui.visuals().weak_text_color(), None);
                        ui.weak("No tablet connected. Plug one in and it will appear here.");
                    });
                });
            return;
        }
        let accent = self.accent();
        let mut clicked = None;
        for (i, t) in self.tablets.iter().enumerate() {
            let selected = self.cfg.tablet.as_deref() == Some(t.name.as_str());
            let border = ui.visuals().widgets.noninteractive.bg_stroke.color;
            let frame = egui::Frame::new()
                .fill(if selected { accent.gamma_multiply(0.12) } else { ui.visuals().faint_bg_color })
                .stroke(if selected { Stroke::new(2.0_f32, accent) } else { Stroke::new(1.0_f32, border) })
                .corner_radius(8)
                .inner_margin(egui::Margin::symmetric(12, 8));
            let card = frame.show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let text = ui.visuals().text_color();
                    tablet_glyph(ui, if selected { accent } else { text }, selected.then_some(accent));
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.strong(&t.name);
                            if selected {
                                badge(ui, "✔ Selected", accent);
                            }
                        });
                        ui.horizontal(|ui| {
                            for kind in t.tools() {
                                ui.label(egui::RichText::new(kind.label()).small());
                            }
                            let now = self.mapped.get(i).copied().unwrap_or(MappedTo::Unknown);
                            ui.weak(format!("·  Now: {}", actions::mapping_label(now, &self.monitors)));
                        });
                    });
                });
            });
            let devices = t.devices.iter().map(|d| format!("{} (id {})", d.name, d.id)).collect::<Vec<_>>();
            let response = ui
                .interact(card.response.rect, ui.scope_id().with(("tablet-card", i)), Sense::click())
                .on_hover_text(format!("{}\n\nClick to configure this tablet.", devices.join("\n")));
            if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if response.clicked() {
                clicked = Some(t.name.clone());
            }
        }
        if clicked.is_some() {
            self.cfg.tablet = clicked;
        }
    }

    /// "✏ Tablet → 🖥 Monitor", i.e. what Apply will do.
    fn summary(&self, ui: &mut egui::Ui) {
        let Some(index) = self.tablets.iter().position(|t| Some(&t.name) == self.cfg.tablet.as_ref()) else {
            return;
        };
        let target = match &self.cfg.target {
            Target::All => MappedTo::All,
            Target::Monitor(name) => {
                self.monitors.iter().position(|m| &m.name == name).map_or(MappedTo::Custom, MappedTo::Monitor)
            }
        };
        ui.horizontal_wrapped(|ui| {
            ui.label("Apply will map");
            ui.strong(format!("✏ {}", self.tablets[index].name));
            ui.label("➡");
            ui.strong(format!("🖥 {}", actions::mapping_label(target, &self.monitors)));
            if self.mapped.get(index) == Some(&target) {
                ui.weak("(already active)");
            }
        });
    }

    /// Accent colour for the current theme.
    fn accent(&self) -> Color32 {
        self.cfg.accent.color(self.look.dark)
    }

    /// Screen markers for every monitor, in the current accent.
    fn marks(&self) -> Vec<MonitorMark> {
        MonitorMark::all(&self.monitors, self.cfg.accent.marker_rgb())
    }

    /// Resolve the theme (asking the desktop in "System" mode, every few
    /// seconds so a desktop switch is followed) and restyle when it changes.
    fn update_look(&mut self, ctx: &egui::Context) {
        let dark = match self.cfg.theme {
            ThemeChoice::Dark => true,
            ThemeChoice::Light => false,
            ThemeChoice::System => {
                if self.look.checked_at.is_none_or(|t| t.elapsed() >= THEME_RECHECK) {
                    self.look.checked_at = Some(Instant::now());
                    // Unknown desktops: keep the current choice (dark at first start).
                    self.look.dark = theme::system_prefers_dark()
                        .or_else(|| ctx.system_theme().map(|t| t == egui::Theme::Dark))
                        .unwrap_or(self.look.dark);
                }
                ctx.request_repaint_after(THEME_RECHECK);
                self.look.dark
            }
        };
        let wanted = Look { dark, accent: self.cfg.accent, applied: true, checked_at: self.look.checked_at };
        if wanted != self.look {
            let egui_theme = if dark { egui::Theme::Dark } else { egui::Theme::Light };
            ctx.set_theme(egui_theme);
            ctx.set_visuals_of(egui_theme, theme::visuals(dark, self.cfg.accent));
            self.look = wanted;
        }
    }

    /// Theme and colour pickers.
    fn appearance(&mut self, ui: &mut egui::Ui) {
        let before = (self.cfg.theme, self.cfg.accent);
        ui.horizontal(|ui| {
            ui.label("🎨 Theme:");
            for choice in ThemeChoice::ALL {
                ui.selectable_value(&mut self.cfg.theme, choice, choice.label());
            }
            ui.add_space(12.0);
            ui.label("Colour:");
            let dark = self.look.dark;
            let swatch = |a: Accent| egui::RichText::new(format!("⏺ {}", a.label())).color(a.color(dark));
            egui::ComboBox::from_id_salt("accent").selected_text(swatch(self.cfg.accent)).show_ui(ui, |ui| {
                for a in Accent::ALL {
                    ui.selectable_value(&mut self.cfg.accent, a, swatch(a));
                }
            });
        });
        if (self.cfg.theme, self.cfg.accent) != before {
            self.look.checked_at = None; // re-read the desktop now
            if let Err(e) = self.cfg.save_appearance() {
                self.set_error(e);
            }
        }
    }

    /// Mark the hovered monitor(s) on the real screens; clear when nothing is hovered.
    fn show_hover(&mut self, hover: Option<Hover>) {
        let Some(b) = &self.backend else { return };
        let marks = match hover {
            None => Vec::new(),
            Some(Hover::All) => self.marks(),
            Some(Hover::Monitor(i)) => self.marks().into_iter().skip(i).take(1).collect(),
        };
        b.highlight(&marks);
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.update_look(&ctx);
        if self.backend.as_ref().is_some_and(|b| b.cheap_scan()) {
            if self.scanned_at.elapsed() >= RESCAN {
                self.refresh(false);
            }
            ctx.request_repaint_after(RESCAN);
        }

        egui::Panel::bottom("status").show(ui, |ui| {
            ui.add_space(4.0);
            let color = if self.status.is_error { ui.visuals().error_fg_color } else { ui.visuals().text_color() };
            ui.horizontal(|ui| {
                ui.colored_label(color, &self.status.text);
                if let Some(b) = &self.backend {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.weak(format!("via {}", b.name()));
                    });
                }
            });
            ui.add_space(4.0);
        });

        let mut hover = None;
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;

                let on_x11 = self.backend.as_ref().is_some_and(|b| b.name() == "X11");
            if backend::is_wayland_session() && on_x11 {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        "⚠ This is a Wayland session, where Tablet Mapper can't change the mapping by itself. \
                     Install OpenTabletDriver (opentabletdriver.net), or choose \"Ubuntu on Xorg\" at the login screen.",
                    );
                }

                self.tablet_list(ui);

                ui.separator();
                ui.strong("Monitors");
                let can_mark = self.backend.as_ref().is_some_and(|b| b.can_mark_screens());
            ui.weak(if can_mark { "Hover to see which screen is which; click to choose." } else { "Click to choose." });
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

                if self.backend.as_ref().is_none_or(|b| b.handles_aspect()) {
                    ui.checkbox(&mut self.cfg.keep_aspect, "Keep tablet aspect ratio (no stretching)").on_hover_text(
                        "Circles stay round. A thin strip of the tablet goes unused so its shape matches the screen.",
                    );
                } else {
                    ui.weak("Aspect ratio: use \"Lock aspect ratio\" in OpenTabletDriver's own window.");
                }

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

                ui.separator();
                self.appearance(ui);
                ui.separator();
                self.summary(ui);

                ui.horizontal(|ui| {
                    if can_mark
                        && ui.button("🔍 Identify screens").clicked()
                        && let Some(b) = &self.backend
                    {
                        let _ = b.identify(&self.marks());
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let can_apply = self.backend.is_some() && !self.tablets.is_empty();
                        let accent = self.accent();
                        let label = egui::RichText::new("  ✔ Apply  ").strong().color(theme::text_on(accent));
                        let apply = egui::Button::new(label).fill(accent);
                        if ui.add_enabled(can_apply, apply).clicked() {
                            self.apply();
                        }
                    });
                });
            });
        });
        self.show_hover(hover);
    }
}

/// Join names for a status message.
fn join(names: &[&String]) -> String {
    names.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
}

/// A small rounded label in the accent colour.
fn badge(ui: &mut egui::Ui, text: &str, accent: Color32) {
    egui::Frame::new().fill(accent).corner_radius(6).inner_margin(egui::Margin::symmetric(6, 1)).show(ui, |ui| {
        ui.label(egui::RichText::new(text).small().color(theme::text_on(accent)));
    });
}

/// A little drawing of a pen tablet: outline in `color`, pen in `pen` if given.
fn tablet_glyph(ui: &mut egui::Ui, color: Color32, pen: Option<Color32>) {
    let (rect, painter) = ui.allocate_painter(Vec2::new(40.0, 30.0), Sense::hover());
    let r = rect.rect;
    let body = egui::Rect::from_min_size(r.min + Vec2::new(1.0, 5.0), Vec2::new(32.0, 22.0));
    painter.rect_stroke(body, CornerRadius::same(4), Stroke::new(1.5_f32, color), StrokeKind::Inside);
    painter.rect_stroke(
        body.shrink(5.0),
        CornerRadius::same(2),
        Stroke::new(1.0_f32, color.gamma_multiply(0.6)),
        StrokeKind::Inside,
    );
    let pen_color = pen.unwrap_or(color);
    painter
        .line_segment([r.min + Vec2::new(27.0, 24.0), r.min + Vec2::new(38.0, 4.0)], Stroke::new(3.0_f32, pen_color));
    painter.circle_filled(r.min + Vec2::new(26.5, 25.0), 1.6, pen_color);
}
