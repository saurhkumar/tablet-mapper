//! The window: three tabs.
//! - Map: pick a tablet and where it points, then Apply (pinned at the bottom).
//! - Screens: the monitor layout and details, for checking which is which.
//! - Settings: look, startup, which driver is used, about.

use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Key, Sense, Stroke, StrokeKind, Vec2};

use crate::actions::{self, MappedTo};
use crate::backend::{self, Backend, Monitor, MonitorMark, Tablet};
use crate::config::{self, Config, Tab, Target};
use crate::icon;
use crate::mapping::Rect;
use crate::theme::{self, Accent, ThemeChoice};

/// How often to re-check the desktop's light/dark setting in "System" mode.
const THEME_RECHECK: Duration = Duration::from_secs(3);
/// How often to look for tablets / monitors being plugged in or out.
const RESCAN: Duration = Duration::from_secs(2);
/// How long an info message stays (errors stay until dismissed).
const MESSAGE_TIME: Duration = Duration::from_secs(5);
/// Tallest the monitor drawing may be, in points: Map tab, Screens tab.
const LAYOUT_MAX_H: [f32; 2] = [170.0, 230.0];
/// Window icon size, in pixels.
const ICON_SIZE: u32 = 128;
/// Project page, shown in About.
const HOMEPAGE: &str = "https://github.com/saurhkumar/tablet-mapper";

/// What the pointer is over this frame, to mark on the real screens.
#[derive(Clone, Copy, PartialEq)]
enum Hover {
    /// One monitor, by index in `App::monitors`.
    Monitor(usize),
    /// The "All monitors" frame.
    All,
}

/// Message shown in the footer.
struct Status {
    /// The text.
    text: String,
    /// Errors are red and stay until dismissed; info fades after a while.
    is_error: bool,
    /// When it was set.
    at: Instant,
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

pub struct App {
    /// Connection to the display system; `None` if it could not be opened.
    backend: Option<Box<dyn Backend>>,
    /// Why the backend could not be opened, for the Settings tab.
    backend_error: Option<String>,
    /// Last error from talking to the backend, `None` when the last scan worked.
    scan_error: Option<String>,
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
    /// Current choices (the mapping part is saved on Apply).
    cfg: Config,
    /// Whether "re-apply at login" is on.
    autostart: bool,
    /// Footer message.
    status: Status,
    /// Look currently applied to the window.
    look: Look,
    /// App icon for the header, uploaded on first use.
    logo: Option<egui::TextureHandle>,
}

pub fn run() -> Result<(), String> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Tablet Mapper")
            .with_app_id("tablet-mapper")
            .with_inner_size([660.0, 600.0])
            .with_min_inner_size([520.0, 480.0])
            .with_icon(egui::IconData { rgba: icon::rgba(ICON_SIZE), width: ICON_SIZE, height: ICON_SIZE }),
        ..Default::default()
    };
    eframe::run_native("Tablet Mapper", options, Box::new(|_cc| Ok(Box::new(App::new())))).map_err(|e| e.to_string())
}

impl App {
    fn new() -> Self {
        let mut app = Self {
            backend: None,
            backend_error: None,
            scan_error: None,
            tablets: Vec::new(),
            mapped: Vec::new(),
            scanned_at: Instant::now(),
            monitors: Vec::new(),
            desktop: Rect { x: 0.0, y: 0.0, w: 1.0, h: 1.0 },
            cfg: Config::load(),
            autostart: config::autostart_enabled(),
            status: Status { text: String::new(), is_error: false, at: Instant::now() },
            look: Look { dark: true, accent: Accent::Sage, applied: false, checked_at: None },
            logo: None,
        };
        if let Some(name) = app.cfg.tablet.clone() {
            app.cfg.target = app.cfg.target_for(&name);
        }
        match backend::open() {
            Ok(b) => {
                app.backend = Some(b);
                app.refresh(true);
            }
            Err(e) => {
                app.backend_error = Some(e.clone());
                app.set_error(e);
            }
        }
        app
    }

    fn set_info(&mut self, text: impl Into<String>) {
        self.status = Status { text: text.into(), is_error: false, at: Instant::now() };
    }

    fn set_error(&mut self, text: impl Into<String>) {
        self.status = Status { text: text.into(), is_error: true, at: Instant::now() };
    }

    fn can_mark(&self) -> bool {
        self.backend.as_ref().is_some_and(|b| b.can_mark_screens())
    }

    // ---------------------------------------------------------------- data

    /// Re-detect tablets and monitors. With `announce`, always report what was
    /// found; otherwise only report plug / unplug changes.
    fn refresh(&mut self, announce: bool) {
        self.scanned_at = Instant::now();
        let Some(b) = &self.backend else { return };
        let found = (|| Ok::<_, String>((b.tablets()?, b.monitors()?, b.desktop()?)))();
        let (tablets, monitors, desktop) = match found {
            Ok(f) => f,
            Err(e) => {
                self.scan_error = Some(e.clone());
                return self.set_error(e);
            }
        };
        self.scan_error = None;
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
        if self.cfg.tablet.as_ref().is_none_or(|n| !self.tablets.iter().any(|t| &t.name == n))
            && let Some(first) = self.tablets.first().map(|t| t.name.clone())
        {
            self.select_tablet(first);
        }
        // Forget a monitor that is no longer connected.
        if let Target::Monitor(name) = &self.cfg.target
            && !self.monitors.iter().any(|m| &m.name == name)
        {
            self.cfg.target = Target::All;
        }
        if let Some(m) = message {
            self.set_info(m);
        }
    }

    /// Switch to `name`, loading the monitor it remembers.
    fn select_tablet(&mut self, name: String) {
        self.cfg.target = self.cfg.target_for(&name);
        self.cfg.tablet = Some(name);
    }

    fn apply(&mut self) {
        let Some(b) = &self.backend else { return };
        let Some(name) = self.cfg.tablet.clone() else { return };
        let result = actions::apply(b.as_ref(), &self.cfg).and_then(|msg| {
            let target = self.cfg.target.clone();
            self.cfg.remember(&name, target);
            self.cfg.save().map(|_| msg)
        });
        match result {
            Ok(msg) => self.set_info(format!("✔ {msg}.")),
            Err(e) => self.set_error(e),
        }
        self.refresh(false); // show the new "Now:" state
    }

    /// Accent colour for the current theme.
    fn accent(&self) -> Color32 {
        self.cfg.accent.color(self.look.dark)
    }

    /// Screen markers for every monitor, in the current accent.
    fn marks(&self) -> Vec<MonitorMark> {
        MonitorMark::all(&self.monitors, self.cfg.accent.marker_rgb())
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

    /// The choice as a `MappedTo`, to compare with what is active.
    fn target_as_mapped(&self) -> MappedTo {
        match &self.cfg.target {
            Target::All => MappedTo::All,
            Target::Monitor(name) => {
                self.monitors.iter().position(|m| &m.name == name).map_or(MappedTo::Custom, MappedTo::Monitor)
            }
        }
    }

    /// Left / right arrow keys step through All, monitor 1, monitor 2, ...
    fn arrow_keys(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() || self.monitors.is_empty() {
            return;
        }
        let (left, right) = ctx.input(|i| (i.key_pressed(Key::ArrowLeft), i.key_pressed(Key::ArrowRight)));
        if !left && !right {
            return;
        }
        let choices: Vec<Target> =
            std::iter::once(Target::All).chain(self.monitors.iter().map(|m| Target::Monitor(m.name.clone()))).collect();
        let at = choices.iter().position(|t| t == &self.cfg.target).unwrap_or(0);
        let n = choices.len();
        let next = if right { (at + 1) % n } else { (at + n - 1) % n };
        self.cfg.target = choices[next].clone();
    }

    // ---------------------------------------------------------------- look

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

    fn save_ui_prefs(&mut self) {
        if let Err(e) = self.cfg.save_ui_prefs() {
            self.set_error(e);
        }
    }

    // ---------------------------------------------------------------- header / footer

    fn header(&mut self, ui: &mut egui::Ui) {
        let logo = self
            .logo
            .get_or_insert_with(|| {
                let image = egui::ColorImage::from_rgba_unmultiplied([64, 64], &icon::rgba(64));
                ui.ctx().load_texture("logo", image, egui::TextureOptions::LINEAR)
            })
            .clone();
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add(egui::Image::new(&logo).fit_to_exact_size(Vec2::splat(26.0)));
            ui.label(egui::RichText::new("Tablet Mapper").strong().size(16.0));
            ui.add_space(14.0);
            let before = self.cfg.tab;
            for (tab, label) in [(Tab::Map, "✏ Map"), (Tab::Screens, "🖥 Screens"), (Tab::Settings, "⚙ Settings")]
            {
                ui.selectable_value(&mut self.cfg.tab, tab, egui::RichText::new(label).size(14.5));
            }
            if self.cfg.tab != before {
                self.save_ui_prefs();
            }
            if let Some(b) = &self.backend {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.weak(format!("via {}", b.name()));
                });
            }
        });
        ui.add_space(4.0);
    }

    /// Map tab: what Apply will do, and the button, always visible.
    fn apply_bar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let index = self.tablets.iter().position(|t| Some(&t.name) == self.cfg.tablet.as_ref());
            if let Some(i) = index {
                let target = self.target_as_mapped();
                ui.label(format!("✏ {}", self.tablets[i].name));
                ui.label("➡");
                ui.strong(format!("🖥 {}", actions::mapping_label(target, &self.monitors)));
                if self.mapped.get(i) == Some(&target) {
                    ui.weak("(already active)");
                }
            } else {
                ui.weak("Connect a tablet to map it.");
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let accent = self.accent();
                let label = egui::RichText::new("  ✔ Apply  ").strong().color(theme::text_on(accent));
                let can_apply = self.backend.is_some() && index.is_some();
                if ui.add_enabled(can_apply, egui::Button::new(label).fill(accent)).clicked() {
                    self.apply();
                }
            });
        });
        ui.add_space(4.0);
    }

    /// The latest message: info fades away, errors stay until dismissed.
    fn status_line(&mut self, ui: &mut egui::Ui) {
        let visible = !self.status.text.is_empty() && (self.status.is_error || self.status.at.elapsed() < MESSAGE_TIME);
        if !visible {
            return;
        }
        if !self.status.is_error {
            ui.ctx().request_repaint_after(MESSAGE_TIME.saturating_sub(self.status.at.elapsed()));
        }
        ui.horizontal(|ui| {
            let color = if self.status.is_error { ui.visuals().error_fg_color } else { ui.visuals().text_color() };
            ui.colored_label(color, &self.status.text);
            if self.status.is_error
                && ui
                    .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.small_button("✕"))
                    .inner
                    .clicked()
            {
                self.status.text.clear();
            }
        });
        ui.add_space(4.0);
    }

    // ---------------------------------------------------------------- Map tab

    fn map_tab(&mut self, ui: &mut egui::Ui, hover: &mut Option<Hover>) {
        let on_x11 = self.backend.as_ref().is_some_and(|b| b.name() == "X11");
        if backend::is_wayland_session() && on_x11 {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "⚠ This is a Wayland session, where Tablet Mapper can't change the mapping by itself. \
                 Install OpenTabletDriver (opentabletdriver.net), or choose \"Ubuntu on Xorg\" at the login screen.",
            );
        }
        if let Some(e) = &self.backend_error {
            ui.colored_label(ui.visuals().error_fg_color, e);
            return;
        }

        section(ui, "TABLET");
        self.tablet_list(ui);

        ui.add_space(6.0);
        section(ui, "MAP TO");
        if self.monitors.is_empty() {
            ui.weak("No monitors found.");
        } else {
            *hover = self.monitor_layout(ui, LAYOUT_MAX_H[0], true);
            ui.weak(if self.can_mark() {
                "Click a monitor, or the frame for all of them. Hover to light up the real screen. Arrow keys work too."
            } else {
                "Click a monitor, or the frame for all of them. Arrow keys work too."
            });
        }

        ui.add_space(4.0);
        if self.backend.as_ref().is_none_or(|b| b.handles_aspect()) {
            ui.checkbox(&mut self.cfg.keep_aspect, "Keep tablet aspect ratio (no stretching)").on_hover_text(
                "Circles stay round. A thin strip of the tablet goes unused so its shape matches the screen.",
            );
        } else {
            ui.weak("Aspect ratio: use \"Lock aspect ratio\" in OpenTabletDriver's own window.");
        }
    }

    /// The discovered tablets as cards; click one to configure it.
    fn tablet_list(&mut self, ui: &mut egui::Ui) {
        let cheap = self.backend.as_ref().is_some_and(|b| b.cheap_scan());
        if self.tablets.is_empty() {
            card_frame(ui, None).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    tablet_glyph(ui, ui.visuals().weak_text_color(), None);
                    ui.weak(if cheap {
                        "No tablet connected. Plug one in and it will appear here."
                    } else {
                        "No tablet connected. Plug one in, then press Refresh."
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("⟳ Refresh").clicked() {
                            self.refresh(true);
                        }
                    });
                });
            });
            return;
        }
        let accent = self.accent();
        let mut clicked = None;
        let mut refresh = false;
        for (i, t) in self.tablets.iter().enumerate() {
            let selected = self.cfg.tablet.as_deref() == Some(t.name.as_str());
            let card = card_frame(ui, selected.then_some(accent)).show(ui, |ui| {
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
                    // Refresh lives on the first card's row, out of the way.
                    if i == 0 {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                            let hint = if cheap {
                                "Tablets are detected automatically; this checks right now."
                            } else {
                                "Look for tablets again (press after plugging one in)."
                            };
                            refresh = ui.small_button("⟳").on_hover_text(hint).clicked();
                        });
                    }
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
        if let Some(name) = clicked {
            self.select_tablet(name);
        }
        if refresh {
            self.refresh(true);
        }
    }

    /// Monitors drawn to scale inside an "All monitors" frame. With `select`,
    /// clicking a monitor (or the frame) changes the choice. Returns what the
    /// pointer is over.
    fn monitor_layout(&mut self, ui: &mut egui::Ui, max_h: f32, select: bool) -> Option<Hover> {
        const PAD: f32 = 10.0;
        const LABEL_H: f32 = 22.0;
        let avail = ui.available_width();
        let scale = ((avail - 2.0 * PAD) / self.desktop.w as f32).min(max_h / self.desktop.h as f32);
        let drawing = Vec2::new(self.desktop.w as f32, self.desktop.h as f32) * scale;
        let size = Vec2::new(avail, drawing.y + 2.0 * PAD + LABEL_H);
        let (response, painter) = ui.allocate_painter(size, if select { Sense::click() } else { Sense::hover() });
        let frame = egui::Rect::from_center_size(response.rect.center(), Vec2::new(drawing.x + 2.0 * PAD, size.y));
        let origin =
            frame.min + Vec2::new(PAD, PAD + LABEL_H) - Vec2::new(self.desktop.x as f32, self.desktop.y as f32) * scale;
        let to_screen = |r: &Rect| {
            egui::Rect::from_min_size(
                origin + Vec2::new(r.x as f32, r.y as f32) * scale,
                Vec2::new(r.w as f32, r.h as f32) * scale,
            )
            .shrink(3.0)
        };

        let visuals = ui.visuals().clone();
        let accent = self.accent();
        let pointer = response.hover_pos();
        let all_selected = select && self.cfg.target == Target::All;
        let tiles: Vec<egui::Rect> = self.monitors.iter().map(|m| to_screen(&m.rect)).collect();
        let over_tile = pointer.and_then(|p| tiles.iter().position(|r| r.contains(p)));
        let over_frame = pointer.is_some_and(|p| frame.contains(p)) && over_tile.is_none();

        // The "All monitors" frame.
        let frame_fill = if all_selected {
            accent.gamma_multiply(0.18)
        } else if over_frame && select {
            visuals.widgets.hovered.bg_fill.gamma_multiply(0.6)
        } else {
            Color32::TRANSPARENT
        };
        let frame_stroke =
            if all_selected { Stroke::new(2.0_f32, accent) } else { visuals.widgets.noninteractive.bg_stroke };
        painter.rect_filled(frame, CornerRadius::same(10), frame_fill);
        painter.rect_stroke(frame, CornerRadius::same(10), frame_stroke, StrokeKind::Inside);
        let label_color = if all_selected { accent } else { visuals.weak_text_color() };
        painter.text(
            frame.min + Vec2::new(PAD + 2.0, PAD + 2.0),
            Align2::LEFT_TOP,
            if all_selected { "✔ All monitors" } else { "All monitors" },
            FontId::proportional(13.0),
            label_color,
        );

        for (i, (m, rect)) in self.monitors.iter().zip(&tiles).enumerate() {
            let selected = select
                && match &self.cfg.target {
                    Target::All => true,
                    Target::Monitor(name) => name == &m.name,
                };
            let fill = match (selected, over_tile == Some(i)) {
                (true, _) => accent,
                (false, true) => visuals.widgets.hovered.bg_fill,
                (false, false) => visuals.widgets.inactive.bg_fill,
            };
            let text = if selected { theme::text_on(accent) } else { visuals.text_color() };
            painter.rect_filled(*rect, CornerRadius::same(6), fill);
            painter.rect_stroke(
                *rect,
                CornerRadius::same(6),
                visuals.widgets.noninteractive.bg_stroke,
                StrokeKind::Inside,
            );
            painter.text(
                rect.left_top() + Vec2::new(8.0, 6.0),
                Align2::LEFT_TOP,
                "🖥",
                FontId::proportional(14.0),
                text,
            );
            let big = (rect.height() * 0.28).clamp(16.0, 30.0);
            painter.text(
                rect.center() - Vec2::new(0.0, big * 0.5),
                Align2::CENTER_CENTER,
                format!("{}", i + 1),
                FontId::proportional(big),
                text,
            );
            let primary = if m.primary { " ★" } else { "" };
            let small = FontId::proportional(12.5);
            painter.text(
                rect.center() + Vec2::new(0.0, big * 0.45),
                Align2::CENTER_CENTER,
                format!("{}{primary}", m.name),
                small.clone(),
                text,
            );
            painter.text(
                rect.center() + Vec2::new(0.0, big * 0.45 + 15.0),
                Align2::CENTER_CENTER,
                format!("{}×{}", m.rect.w, m.rect.h),
                small,
                text,
            );
        }

        if select && response.clicked() {
            match over_tile {
                Some(i) => self.cfg.target = Target::Monitor(self.monitors[i].name.clone()),
                None if over_frame => self.cfg.target = Target::All,
                None => {}
            }
        }
        if select && (over_tile.is_some() || over_frame) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let marks = self.can_mark();
        if let Some(i) = over_tile {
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
                if marks {
                    ui.weak("Marked on the real screen.");
                }
            });
            Some(Hover::Monitor(i))
        } else if over_frame {
            Some(Hover::All)
        } else {
            None
        }
    }

    // ---------------------------------------------------------------- Screens tab

    fn screens_tab(&mut self, ui: &mut egui::Ui, hover: &mut Option<Hover>) {
        if self.monitors.is_empty() {
            ui.weak("No monitors found.");
            return;
        }
        section(ui, "LAYOUT");
        *hover = self.monitor_layout(ui, LAYOUT_MAX_H[1], false);
        if self.can_mark() {
            ui.weak("Hover over a monitor, or a row below, to light up the real screen.");
        }

        ui.add_space(8.0);
        section(ui, "DETAILS");
        let mut row_hover = None;
        egui::Grid::new("monitors").striped(true).spacing([18.0, 6.0]).show(ui, |ui| {
            for title in ["#", "Name", "Resolution", "Position", "Primary"] {
                ui.strong(title);
            }
            ui.end_row();
            for (i, m) in self.monitors.iter().enumerate() {
                let cells = [
                    format!("{}", i + 1),
                    m.name.clone(),
                    format!("{}×{}", m.rect.w, m.rect.h),
                    format!("{}, {}", m.rect.x, m.rect.y),
                    if m.primary { "★".to_string() } else { String::new() },
                ];
                let mut hovered = false;
                for cell in cells {
                    hovered |= ui.label(cell).hovered();
                }
                if hovered {
                    row_hover = Some(Hover::Monitor(i));
                }
                ui.end_row();
            }
        });
        if row_hover.is_some() {
            *hover = row_hover;
        }

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if self.can_mark()
                && ui.button("🔍 Identify screens").on_hover_text("Show every monitor's number for a moment.").clicked()
                && let Some(b) = &self.backend
            {
                let _ = b.identify(&self.marks());
            }
            if ui.button("⟳ Refresh").clicked() {
                self.refresh(true);
            }
        });
    }

    // ---------------------------------------------------------------- Settings tab

    fn settings_tab(&mut self, ui: &mut egui::Ui) {
        section(ui, "APPEARANCE");
        let before = (self.cfg.theme, self.cfg.accent);
        egui::Grid::new("appearance").spacing([18.0, 10.0]).show(ui, |ui| {
            ui.label("Theme");
            ui.horizontal(|ui| {
                for choice in ThemeChoice::ALL {
                    ui.selectable_value(&mut self.cfg.theme, choice, choice.label());
                }
            });
            ui.end_row();
            ui.label("Colour");
            ui.horizontal(|ui| {
                for a in Accent::ALL {
                    if swatch(ui, a.color(self.look.dark), a.label(), self.cfg.accent == a) {
                        self.cfg.accent = a;
                    }
                }
            });
            ui.end_row();
        });
        if (self.cfg.theme, self.cfg.accent) != before {
            self.look.checked_at = None; // re-read the desktop now
            self.save_ui_prefs();
        }

        ui.add_space(10.0);
        section(ui, "STARTUP");
        let before = self.autostart;
        ui.checkbox(&mut self.autostart, "Re-apply my mapping when I log in")
            .on_hover_text("Each connected tablet goes back to the monitor it was last mapped to.");
        if self.autostart != before {
            match config::set_autostart(self.autostart) {
                Ok(()) => {
                    self.set_info(if self.autostart { "Will re-apply at login." } else { "Login re-apply turned off." })
                }
                Err(e) => {
                    self.autostart = before;
                    self.set_error(e);
                }
            }
        }

        ui.add_space(10.0);
        section(ui, "DRIVER");
        match (&self.backend, &self.backend_error) {
            (Some(b), _) => {
                let how = if b.name() == "X11" {
                    "Built in: talks to the X server directly. Nothing else needed."
                } else {
                    "OpenTabletDriver: Tablet Mapper asks it to map your tablets."
                };
                ui.horizontal(|ui| {
                    ui.strong(b.name());
                    match &self.scan_error {
                        None => ui.colored_label(self.accent(), "✔ working"),
                        Some(_) => ui.colored_label(ui.visuals().warn_fg_color, "⚠ problem"),
                    };
                });
                ui.weak(how);
                if let Some(e) = &self.scan_error {
                    ui.colored_label(ui.visuals().error_fg_color, e);
                }
            }
            (None, Some(e)) => {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
            (None, None) => {}
        }

        ui.add_space(10.0);
        section(ui, "ABOUT");
        ui.label(format!("Tablet Mapper {} · MIT license", env!("CARGO_PKG_VERSION")));
        ui.horizontal(|ui| {
            ui.weak("Project page, bug reports and tablet reports:");
            ui.add(egui::Label::new(egui::RichText::new(HOMEPAGE).monospace()).selectable(true));
        });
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
        if self.cfg.tab == Tab::Map {
            self.arrow_keys(&ctx);
        }

        egui::Panel::top("header").show(ui, |ui| self.header(ui));
        egui::Panel::bottom("footer").show(ui, |ui| {
            if self.cfg.tab == Tab::Map {
                self.apply_bar(ui);
            }
            self.status_line(ui);
        });

        let mut hover = None;
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.add_space(4.0);
                match self.cfg.tab {
                    Tab::Map => self.map_tab(ui, &mut hover),
                    Tab::Screens => self.screens_tab(ui, &mut hover),
                    Tab::Settings => self.settings_tab(ui),
                }
            });
        });
        self.show_hover(hover);
    }
}

// -------------------------------------------------------------------- small widgets

/// Join names for a status message.
fn join(names: &[&String]) -> String {
    names.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
}

/// A small, quiet section heading.
fn section(ui: &mut egui::Ui, title: &str) {
    ui.label(egui::RichText::new(title).small().strong().color(ui.visuals().weak_text_color()));
}

/// The frame of a card; `selected` gives it an accent outline and tint.
fn card_frame(ui: &egui::Ui, selected: Option<Color32>) -> egui::Frame {
    let border = ui.visuals().widgets.noninteractive.bg_stroke.color;
    egui::Frame::new()
        .fill(selected.map_or(ui.visuals().faint_bg_color, |a| a.gamma_multiply(0.12)))
        .stroke(selected.map_or(Stroke::new(1.0_f32, border), |a| Stroke::new(2.0_f32, a)))
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(12, 8))
}

/// A small rounded label in the accent colour.
fn badge(ui: &mut egui::Ui, text: &str, accent: Color32) {
    egui::Frame::new().fill(accent).corner_radius(6).inner_margin(egui::Margin::symmetric(6, 1)).show(ui, |ui| {
        ui.label(egui::RichText::new(text).small().color(theme::text_on(accent)));
    });
}

/// A round colour swatch with its name; returns true when clicked.
fn swatch(ui: &mut egui::Ui, color: Color32, name: &str, selected: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(64.0, 54.0), Sense::click());
    let center = rect.center_top() + Vec2::new(0.0, 14.0);
    let painter = ui.painter();
    if selected {
        painter.circle_stroke(center, 13.0, Stroke::new(2.0_f32, ui.visuals().text_color()));
    } else if response.hovered() {
        painter.circle_stroke(center, 13.0, Stroke::new(1.0_f32, ui.visuals().weak_text_color()));
    }
    painter.circle_filled(center, 10.0, color);
    let text = if selected { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
    painter.text(
        rect.center_bottom() - Vec2::new(0.0, 6.0),
        Align2::CENTER_BOTTOM,
        name,
        FontId::proportional(12.0),
        text,
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.clicked()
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
