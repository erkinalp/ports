//! CadCraft Studio's start screen (the hub: studio/hub/hub.js + index.html, laid out as Studio 0.14.0's page since
//! 2026-12-11), shown while no document is open: the bar with the version, the eight apps as tiles with their layer
//! colours, role and short line (the site catalog's words), recent files from every app, the Open a file card, What's
//! new with the update status ([`crate::hubupdates`]), help, and the footer line. Words come from the hub's own language
//! file (`assets/lang/studio/en.json`, 0.5's, with 0.14.0's additions in `assets/lang/studio/0.14.0/en.json`) and the
//! catalog (`assets/lang/catalog/en.json`).
//!
//! Not here from 0.14.0's hub, because this build has no account, no network client and no shell behind it: the add-ons
//! line and its download dialog, sign-in, cloud files, the live-session card, the windows list, offline copies, the
//! site's news posts, Connect your AI and the Settings › Studio cards.
//!
//! Every button is a command (`hub.open`, `hub.sample`, `hub.recent`, `file.new`, `file.open`), so the screen works
//! headless too.

use egui::{Color32, RichText};
use serde_json::Value;

use crate::{Params, UiApp, theme::Tokens};

/// The eight apps in lineup order: (slug, name, layer colour light, layer colour dark).
pub const APPS: [(&str, &str, [u8; 3], [u8; 3]); 8] = [
    ("cadcraft", "CadCraft", [0xB3, 0x12, 0x2E], [0xFF, 0x5A, 0x6E]),
    ("bimcraft", "BimCraft", [0x1E, 0x48, 0xC8], [0x6E, 0x95, 0xFF]),
    ("modelcraft", "ModelCraft", [0xA8, 0x4A, 0x00], [0xFF, 0x9A, 0x3C]),
    ("markupcraft", "MarkupCraft", [0x9A, 0x1F, 0x86], [0xF0, 0x6B, 0xDC]),
    ("takeoffcraft", "TakeoffCraft", [0x8A, 0x62, 0x00], [0xF2, 0xC2, 0x30]),
    ("civilcraft", "CivilCraft", [0x17, 0x70, 0x3A], [0x4B, 0xD3, 0x7B]),
    ("detailcraft", "DetailCraft", [0x5B, 0x3C, 0xC4], [0xA7, 0x8B, 0xFA]),
    ("partcraft", "PartCraft", [0x00, 0x70, 0x7E], [0x3F, 0xD6, 0xE6]),
];

/// The command that opens an app's sample in this build (None: the app has no sample here yet).
pub fn sample_command(slug: &str) -> Option<&'static str> {
    match slug {
        "cadcraft" => Some("file.sample"),
        "bimcraft" => Some("file.sample.ifc"),
        "modelcraft" => Some("view.model.sample"),
        "civilcraft" => Some("civil.sample"),
        "detailcraft" => Some("detail.sample"),
        "partcraft" => Some("part.sample"),
        _ => None,
    }
}

/// The language now, as a tag.
pub fn loc() -> &'static str {
    cc_lang::locale().code()
}

fn lang_of(locale: &str) -> cc_lang::Locale {
    cc_lang::Locale::parse(locale).unwrap_or_default()
}

/// The hub's word for a key (English when the locale lacks it; the key itself when nothing has it).
pub fn t(locale: &str, key: &str) -> String {
    crate::lang::STUDIO.get_in(lang_of(locale), key).and_then(Value::as_str).map_or_else(|| key.to_string(), str::to_string)
}

/// `t(key, {n})` with a plural form.
pub fn tn(locale: &str, key: &str, n: usize) -> String {
    let s = match crate::lang::STUDIO.get_in(lang_of(locale), key) {
        Some(Value::Object(o)) => cc_lang::plural(o, Some(&n.to_string())).unwrap_or(key).to_string(),
        Some(Value::String(s)) => s.clone(),
        _ => key.to_string(),
    };
    s.replace("{n}", &n.to_string())
}

/// An app's catalog word (role / short / tagline).
pub fn word(locale: &str, slug: &str, field: &str) -> String {
    let k = format!("catalog.{slug}.{field}");
    crate::lang::SITE.get_in(lang_of(locale), &k).and_then(Value::as_str).map(str::to_string).unwrap_or_default()
}

/// A file the person opened or saved, newest first (the hub's recent list).
#[derive(Debug, Clone, PartialEq)]
pub struct Recent {
    pub name: String,
    /// the folder it came from (desktop), so it can be opened again
    pub dir: Option<String>,
    pub app: &'static str,
    /// milliseconds since 1970
    pub when: f64,
}

/// Milliseconds since 1970 (0 where the platform gives no clock).
pub fn now_ms() -> f64 {
    web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(0.0, |d| d.as_millis() as f64)
}

/// The hub's own state.
#[derive(Debug, Clone, Default)]
pub struct Hub {
    pub recent: Vec<Recent>,
    /// the recent list's app filter ("" = all apps)
    pub filter: String,
    pub show_help: bool,
}

pub const MAX_RECENT: usize = 30;

impl Hub {
    /// Note a file that was opened (the newest goes first; the same file moves up).
    pub fn note(&mut self, name: &str, dir: Option<&str>, app: &'static str, when: f64) {
        if app == "studio" {
            return;
        }
        self.recent.retain(|r| !(r.name == name && r.dir.as_deref() == dir));
        self.recent.insert(0, Recent { name: name.to_string(), dir: dir.map(str::to_string), app, when });
        self.recent.truncate(MAX_RECENT);
    }
    /// The language now (the hub's switch sets it for every app: [`cc_lang::set`]).
    pub fn loc(&self) -> &'static str {
        cc_lang::locale().code()
    }
}

/// The app that reads a file, by its name (the hub's routing: drawings → CadCraft, models → BimCraft …; a PDF goes to
/// MarkupCraft, the same as the fork's sheet view opens it).
pub fn app_for(name: &str) -> &'static str {
    let lower = name.to_ascii_lowercase();
    let ext = lower.rsplit_once('.').map_or("", |(_, e)| e);
    if lower.ends_with(".takeoff.json") {
        return "takeoffcraft";
    }
    if lower.ends_with(".partcraft.json") || ext == "pcscript" {
        return "partcraft";
    }
    match ext {
        "dwg" | "dxf" => "cadcraft",
        "ifc" => "bimcraft",
        "modelcraft" | "skp" | "obj" | "glb" | "gltf" | "dae" | "stl" => "modelcraft",
        "pdf" => "markupcraft",
        "csv" | "txt" | "xml" | "landxml" => "civilcraft",
        _ => "cadcraft",
    }
}

/// Relative time, as host.js `whenText` with `Intl.RelativeTimeFormat('en', { numeric: 'auto' })`: "now", "5 minutes
/// ago", "2 hours ago", "yesterday", "3 days ago"; a week or more away, the date on `zone`'s wall clock ("Oct 12,
/// 2026": `toLocaleDateString('en', { dateStyle: 'medium' })`). In es-MX, as `Intl.RelativeTimeFormat('es-MX')`:
/// "ahora", "hace 5 minutos", "ayer", "anteayer", "dentro de 2 horas", and the date as "2 oct 2026".
pub fn when(ms: f64, now: f64, zone: cc_clock::Zone) -> String {
    when_text(ms, now, zone)
}

fn when_text(ms: f64, now: f64, zone: cc_clock::Zone) -> String {
    if cc_lang::is_es() {
        return when_text_es(ms, now, zone);
    }
    // Math.round: halves toward +∞
    let js_round = |x: f64| (x + 0.5).floor();
    let diff = js_round((ms - now) / 1000.0);
    let abs = diff.abs();
    let rel = |n: f64, unit: &str| {
        let k = n.abs();
        let units = format!("{k} {unit}{}", if k == 1.0 { "" } else { "s" });
        if n < 0.0 { format!("{units} ago") } else { format!("in {units}") }
    };
    if !diff.is_finite() {
        return String::new();
    }
    if abs < 45.0 {
        "now".into()
    } else if abs < 3600.0 {
        rel(js_round(diff / 60.0), "minute")
    } else if abs < 86_400.0 {
        rel(js_round(diff / 3600.0), "hour")
    } else if abs < 7.0 * 86_400.0 {
        let n = js_round(diff / 86_400.0);
        if n == -1.0 {
            "yesterday".into()
        } else if n == 1.0 {
            "tomorrow".into()
        } else {
            rel(n, "day")
        }
    } else {
        cc_markup::js::short_date_en(zone.local_ms(ms))
    }
}

fn when_text_es(ms: f64, now: f64, zone: cc_clock::Zone) -> String {
    let js_round = |x: f64| (x + 0.5).floor();
    let diff = js_round((ms - now) / 1000.0);
    if !diff.is_finite() {
        return String::new();
    }
    let abs = diff.abs();
    let rel = |n: f64, one: &str, many: &str| {
        let k = n.abs();
        let units = format!("{k} {}", if k == 1.0 { one } else { many });
        if n < 0.0 { format!("hace {units}") } else { format!("dentro de {units}") }
    };
    if abs < 45.0 {
        "ahora".into()
    } else if abs < 3600.0 {
        rel(js_round(diff / 60.0), "minuto", "minutos")
    } else if abs < 86_400.0 {
        rel(js_round(diff / 3600.0), "hora", "horas")
    } else if abs < 7.0 * 86_400.0 {
        let n = js_round(diff / 86_400.0);
        match n {
            -1.0 => "ayer".into(),
            -2.0 => "anteayer".into(),
            1.0 => "mañana".into(),
            2.0 => "pasado mañana".into(),
            _ => rel(n, "día", "días"),
        }
    } else {
        // toLocaleDateString('es-MX', { dateStyle: 'medium' }) → "2 oct 2026"
        const MESES: [&str; 12] = ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"];
        let en = cc_markup::js::short_date_en(zone.local_ms(ms));
        // "Oct 2, 2026" → its parts
        let mut it = en.split([' ', ',']).filter(|x| !x.is_empty());
        let (m, d, y) = (it.next().unwrap_or(""), it.next().unwrap_or(""), it.next().unwrap_or(""));
        const EN: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        let mes = EN.iter().position(|x| *x == m).and_then(|i| MESES.get(i)).copied().unwrap_or(m);
        format!("{d} {mes} {y}")
    }
}

fn layer(slug: &str, dark: bool) -> Color32 {
    APPS.iter().find(|a| a.0 == slug).map_or(Color32::GRAY, |a| {
        let c = if dark { a.3 } else { a.2 };
        Color32::from_rgb(c[0], c[1], c[2])
    })
}

/// Draw the start screen; actions go through `app.run`. Laid out as the 0.7 website's apps page (/apps): the drafting
/// grid behind a 1200 px column, the eyebrow and the wide heading, then "Your apps" between dimension ticks, a card
/// per app (sheet-2, 1 px ink edge, 4 px app colour at the left, the swatch, the wide name™, the role, the short line,
/// a drawing of its work, the action button), SuperCadCraft, recent files and help.
/// The words of a hub key: 0.5's file, then what Studio 0.14.0's adds (English when the locale lacks it).
fn t14(locale: &str, key: &str) -> String {
    match crate::lang::STUDIO.get_in(lang_of(locale), key).and_then(Value::as_str) {
        Some(s) => s.to_string(),
        None => crate::lang::STUDIO_0140.get(key).and_then(Value::as_str).map_or_else(|| key.to_string(), str::to_string),
    }
}

/// The least width of a tile (hub.css `.studio-tiles`: `minmax(15.5rem, 1fr)`) and the gap between tiles.
const TILE_MIN: f32 = 248.0;
const TILE_GAP: f32 = 16.0;
/// The side column's width (hub.css `.studio-main`: 22rem) and the width under which it goes below the main one.
const SIDE_W: f32 = 352.0;
const ONE_COLUMN_BELOW: f32 = 1100.0;

/// How many tiles go in a row of this width (hub.css `repeat(auto-fill, minmax(15.5rem, 1fr))`), at least one.
pub fn tiles_per_row(width: f32) -> usize {
    if !width.is_finite() || width < TILE_MIN {
        return 1;
    }
    // a small whole number: the width is a window's
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = ((width + TILE_GAP) / (TILE_MIN + TILE_GAP)).floor() as usize;
    n.clamp(1, APPS.len())
}

/// A section heading (hub.css `.studio-h`).
fn heading(ui: &mut egui::Ui, t: &Tokens, text: &str) {
    ui.label(RichText::new(text).font(crate::theme::bold(17.0)).color(t.text_strong));
}

/// A small bordered word in the bar (hub.css `.studio-bar-tag`).
fn bar_tag(ui: &mut egui::Ui, t: &Tokens, text: &str) -> egui::Response {
    egui::Frame::new()
        .stroke(egui::Stroke::new(1.0, t.line))
        .corner_radius(t.radius)
        .inner_margin(egui::Margin { left: 6, right: 6, top: 0, bottom: 0 })
        .show(ui, |ui| ui.label(RichText::new(text).size(14.0).color(t.text_dim)))
        .response
}

/// Studio's start screen as 0.14.0's hub page lays it out (`hub/index.html`, `hub.css`): the apps as tiles and the
/// recent files in the main column; the Open a file card, Help and What's new with the update status beside them
/// (below them in a window under 1100 px); the footer line. The page's own bar is not drawn: the window's bar above it
/// already has the name, the test-version tag, Open, Help and Settings.
pub fn ui(app: &mut UiApp, ui: &mut egui::Ui) {
    use crate::shell;
    use crate::theme::{bold, semi};
    let t0: Tokens = app.tokens;
    let dark = app.preset.is_dark();
    let loc = app.hub.loc().to_string();
    let now = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(0.0, |d| d.as_millis() as f64);
    let zone = app.zone;
    let version = t14(&loc, "tile.version").replace("{v}", env!("CARGO_PKG_VERSION"));
    let act: std::cell::RefCell<Option<(String, Params)>> = std::cell::RefCell::new(None);
    let set = |id: &str, p: Params| *act.borrow_mut() = Some((id.to_string(), p));
    egui::CentralPanel::default().frame(egui::Frame::new().fill(t0.panel_darker)).show(ui, |ui| {
        paper_grid(ui.painter(), ui.max_rect(), &t0, dark);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let full = ui.available_width();
            // hub.css .studio-main: at most 96rem wide, 1.25rem at the sides, 1.5rem above
            let col = full.min(1536.0);
            let pad = 20.0;
            let w = (col - 2.0 * pad).max(TILE_MIN);
            let two = col >= ONE_COLUMN_BELOW;
            let main_w = if two { w - SIDE_W - 24.0 } else { w };
            let side_w = if two { SIDE_W } else { w };
            ui.horizontal_top(|ui| {
                ui.add_space(((full - col) / 2.0).max(0.0) + pad);
                ui.vertical(|ui| {
                    ui.add_space(24.0);
                    let main = |ui: &mut egui::Ui| {
                        ui.set_width(main_w);
                        ui.spacing_mut().item_spacing.y = 8.0;
                        // the reference's bar carries the version; here the window's own bar is above this page, so the
                        // version tag sits on the heading's line
                        ui.horizontal(|ui| {
                            heading(ui, &t0, &t14(&loc, "apps.title"));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                bar_tag(ui, &t0, &version).on_hover_text(t14(&loc, "tile.version.title"));
                            });
                        });
                        ui.add_space(4.0);
                        let cols = tiles_per_row(main_w);
                        let cw = (main_w - TILE_GAP * (cols.saturating_sub(1)) as f32) / cols as f32;
                        // tiles of a row are as tall as the tallest (hub.css: the grid stretches them)
                        let text_w = cw - 38.0;
                        let lines_of = |ui: &egui::Ui, text: &str| {
                            ui.painter().layout(text.to_string(), egui::FontId::proportional(14.0), t0.text_dim, text_w).rows.len().max(1)
                        };
                        for row in APPS.chunks(cols) {
                            let most = row.iter().map(|(slug, ..)| lines_of(ui, &word(&loc, slug, "short"))).max().unwrap_or(1);
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = TILE_GAP;
                                for (slug, name, _, _) in row {
                                    let c = layer(slug, dark);
                                    ui.vertical(|ui| {
                                        ui.set_width(cw);
                                        card(ui, &t0, Some(c), cw, |ui| {
                                            ui.spacing_mut().item_spacing.y = 4.0;
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 8.0;
                                                shell::swatch(ui, &t0, 12.0, c);
                                                ui.label(RichText::new(*name).font(bold(17.0)).color(c));
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    ui.label(RichText::new(&version).size(14.0).color(t0.text_dim))
                                                        .on_hover_text(t14(&loc, "tile.version.title"));
                                                });
                                            });
                                            ui.label(RichText::new(word(&loc, slug, "role")).font(semi(14.0)).color(t0.text));
                                            let short = word(&loc, slug, "short");
                                            let fewer = most.saturating_sub(lines_of(ui, &short));
                                            ui.label(RichText::new(short).size(14.0).line_height(Some(21.0)).color(t0.text_dim));
                                            ui.add_space(6.0 + 21.0 * fewer as f32);
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 8.0;
                                                // the tile's Open: this build opens an app on its sample, or asks for a file
                                                // where the app has none
                                                let open = shell::action_button(ui, &t0, "", &t14(&loc, "tile.open"), true)
                                                    .on_hover_text(format!("{} {name}", t14(&loc, "tile.open")));
                                                if open.clicked() {
                                                    match sample_command(slug) {
                                                        Some(_) => {
                                                            set("hub.sample", Params { name: Some((*slug).into()), ..Default::default() })
                                                        }
                                                        None => set("file.open", Params::default()),
                                                    }
                                                }
                                                if *slug == "cadcraft"
                                                    && shell::action_button(
                                                        ui,
                                                        &t0,
                                                        "",
                                                        &crate::lang::t0(&crate::lang::CADCRAFT, "app.new_drawing"),
                                                        false,
                                                    )
                                                    .on_hover_text(crate::lang::t0(&crate::lang::CADCRAFT, "input.cmd.file.new"))
                                                    .clicked()
                                                {
                                                    set("file.new", Params::default());
                                                }
                                                // MRK-014: MarkupCraft's "Start with a blank page" (ui.inc
                                                // `hint.button.new`, data-act="new" → newBlank())
                                                if *slug == "markupcraft"
                                                    && shell::action_button(
                                                        ui,
                                                        &t0,
                                                        "",
                                                        &crate::lang::t0(&crate::lang::MARKUPCRAFT, "hint.button.new"),
                                                        false,
                                                    )
                                                    .on_hover_text(crate::lang::t0(&crate::lang::MARKUPCRAFT, "tool.new.title"))
                                                    .clicked()
                                                {
                                                    set("markup.new", Params::default());
                                                }
                                            });
                                        });
                                    });
                                }
                            });
                            ui.add_space(TILE_GAP - 8.0);
                        }
                        ui.add_space(16.0);
                        heading(ui, &t0, &t14(&loc, "recent.title"));
                        let recent = app.hub.recent.clone();
                        if recent.is_empty() {
                            ui.label(RichText::new(t14(&loc, "recent.empty")).size(14.0).color(t0.text_dim));
                        } else {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(t14(&loc, "recent.filter")).font(semi(14.0)).color(t0.text_dim));
                                let chip = |ui: &mut egui::Ui, key: &str, label: String| {
                                    if shell::toggle(ui, &t0, &label, app.hub.filter == key).clicked() {
                                        set("hub.filter", Params { name: Some(key.into()), ..Default::default() });
                                    }
                                };
                                chip(ui, "", t14(&loc, "recent.all"));
                                for (slug, name, _, _) in APPS {
                                    if recent.iter().any(|r| r.app == slug) {
                                        chip(ui, slug, name.to_string());
                                    }
                                }
                            });
                            for (i, r) in recent.iter().enumerate().filter(|(_, r)| app.hub.filter.is_empty() || r.app == app.hub.filter) {
                                ui.horizontal(|ui| {
                                    shell::swatch(ui, &t0, 12.0, layer(r.app, dark));
                                    let can = r.dir.is_some();
                                    let resp = ui.add_enabled(
                                        can,
                                        egui::Button::new(RichText::new(&r.name).font(semi(15.0)).color(t0.text)).frame(false),
                                    );
                                    if resp.clicked() {
                                        set("hub.recent", Params { index: Some(i), ..Default::default() });
                                    }
                                    if !can {
                                        resp.on_disabled_hover_text(t14(&loc, "recent.noreopen"));
                                    }
                                    ui.label(
                                        RichText::new(t14(&loc, "recent.opened").replace("{when}", &when_text(r.when, now, zone)))
                                            .size(14.0)
                                            .color(t0.text_dim),
                                    );
                                });
                            }
                        }
                    };
                    let side = |ui: &mut egui::Ui| {
                        ui.set_width(side_w);
                        ui.spacing_mut().item_spacing.y = 16.0;
                        // Open a file (hub.css .studio-drop)
                        card(ui, &t0, None, side_w, |ui| {
                            ui.spacing_mut().item_spacing.y = 8.0;
                            heading(ui, &t0, &t14(&loc, "drop.title"));
                            ui.label(RichText::new(t14(&loc, "drop.body")).size(14.0).line_height(Some(21.0)).color(t0.text));
                            if shell::action_button(ui, &t0, "folder2-open", &t14(&loc, "open.button"), true)
                                .on_hover_text(t14(&loc, "open.title"))
                                .clicked()
                            {
                                set("file.open", Params::default());
                            }
                        });
                        // Help, where the reference opens a dialog: the same four topics, folded, in a card
                        card(ui, &t0, None, side_w, |ui| {
                            ui.spacing_mut().item_spacing.y = 6.0;
                            heading(ui, &t0, &t14(&loc, "help.title"));
                            for k in ["start", "open", "recent", "assistants"] {
                                egui::CollapsingHeader::new(
                                    RichText::new(t14(&loc, &format!("help.{k}.title"))).font(bold(14.0)).color(t0.text_strong),
                                )
                                .id_salt(("hub-help", k))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(t14(&loc, &format!("help.{k}.body")))
                                            .size(14.0)
                                            .line_height(Some(21.0))
                                            .color(t0.text_dim),
                                    );
                                });
                            }
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing.x = 12.0;
                                if shell::action_button(
                                    ui,
                                    &t0,
                                    "question-circle",
                                    &crate::edit::lang_text("shell.newhere.title", &[]),
                                    false,
                                )
                                .on_hover_text(crate::edit::lang_text("shell.newhere.offer", &[("app", "CadCraft Studio".into())]))
                                .clicked()
                                {
                                    set("app.newhere", Params::default());
                                }
                                ui.hyperlink_to(
                                    RichText::new("getcadcraft.com/tutorials").font(semi(14.0)),
                                    "https://getcadcraft.com/tutorials",
                                );
                            });
                        });
                        // What's new, with the update status (hub.js renderNews)
                        card(ui, &t0, None, side_w, |ui| {
                            ui.spacing_mut().item_spacing.y = 6.0;
                            heading(ui, &t0, &t14(&loc, "news.title"));
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.label(RichText::new(t14(&loc, "studio.name")).font(bold(14.0)).color(t0.text_strong));
                                ui.label(RichText::new(&version).size(14.0).color(t0.text_dim));
                            });
                            ui.label(RichText::new(t14(&loc, "news.none")).size(14.0).color(t0.text_dim));
                            ui.add_space(4.0);
                            ui.label(RichText::new(t14(&loc, "updates.title")).font(bold(14.0)).color(t0.text_strong));
                            // no updater here: only the reason is said (the reference's "One update covers…" line goes with a check)
                            let view = crate::hubupdates::updates_view(&crate::hubupdates::this_build());
                            if let Some(why) = view.check_why {
                                ui.label(RichText::new(t14(&loc, why)).size(14.0).line_height(Some(21.0)).color(t0.text_dim));
                            }
                        });
                    };
                    if two {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 24.0;
                            ui.vertical(main);
                            ui.vertical(side);
                        });
                    } else {
                        ui.vertical(main);
                        ui.add_space(24.0);
                        ui.vertical(side);
                    }
                    ui.add_space(24.0);
                    ui.label(RichText::new(t14(&loc, "foot.line")).size(14.0).color(t0.text_dim));
                    ui.add_space(32.0);
                });
            });
        });
    });
    if let Some((id, p)) = act.into_inner()
        && let Err(e) = app.run(&id, &p)
    {
        app.error = Some(e);
    }
}

/// The website's drafting paper (site.css body): 8 px and 40 px grid lines in paper space, the same grid as dots in
/// model space. One 40 × 40 tile is drawn once per look and repeated by the GPU (one quad per frame).
fn paper_grid(p: &egui::Painter, r: egui::Rect, t: &Tokens, dark: bool) {
    let minor = t.canvas_grid.gamma_multiply(0.45);
    let major = t.canvas_grid.gamma_multiply(0.95);
    let key = egui::Id::unique(("cc-paper-tile", dark, minor, major));
    let ctx = p.ctx();
    let tex = ctx.data(|d| d.get_temp::<egui::TextureHandle>(key)).unwrap_or_else(|| {
        let n = 40usize;
        let mut img = egui::ColorImage::filled([n, n], Color32::TRANSPARENT);
        for y in 0..n {
            for x in 0..n {
                let c = if dark {
                    // dots: 1.25 px at every 40 px, 0.8 px at every 8 px (one pixel each at 100 %)
                    if x == 0 && y == 0 || (x <= 1 && y <= 1 && (x + y) <= 1) {
                        major
                    } else if x % 8 == 0 && y % 8 == 0 {
                        minor
                    } else {
                        continue;
                    }
                } else if x == 0 || y == 0 {
                    major
                } else if x % 8 == 0 || y % 8 == 0 {
                    minor
                } else {
                    continue;
                };
                if let Some(px) = img.pixels.get_mut(y * n + x) {
                    *px = c;
                }
            }
        }
        let h = ctx.load_texture("cc-paper-tile", img, egui::TextureOptions::NEAREST_REPEAT);
        ctx.data_mut(|d| d.insert_temp(key, h.clone()));
        h
    });
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(r.width() / 40.0, r.height() / 40.0));
    p.image(tex.id(), r, uv, Color32::WHITE);
}

/// The website's dimension-line divider (site.css .dim-divider): a 1 px ink line with ticks at both ends, the label
/// (20 px bold, 112 % wide) in the middle.
/// One card (hub.css `.studio-tile`, `.studio-card`): sheet-2, a 1 px line, 16 px inside; a tile has 5 px of its
/// app's colour at the left.
fn card(ui: &mut egui::Ui, t: &Tokens, c: Option<Color32>, w: f32, add: impl FnOnce(&mut egui::Ui)) {
    let left = if c.is_some() { 20 } else { 16 };
    let r = egui::Frame::new()
        .fill(t.panel)
        .stroke(egui::Stroke::new(1.0, t.line))
        .corner_radius(t.radius)
        .inner_margin(egui::Margin { left, right: 16, top: 14, bottom: 14 })
        .show(ui, |ui| {
            ui.set_width(w - f32::from(left) - 18.0);
            add(ui);
        });
    if let Some(c) = c {
        let rr = r.response.rect;
        ui.painter().rect_filled(egui::Rect::from_min_max(rr.min, egui::pos2(rr.left() + 5.0, rr.bottom())), 0.0, c);
    }
}

/// The app slug as a static string (recent lists read back from a file).
pub fn app_static(s: &str) -> &'static str {
    APPS.iter().map(|a| a.0).find(|a| *a == s).unwrap_or("cadcraft")
}

/// The hub's commands: `hub.sample` {name: app}, `hub.recent` {index}, `hub.filter` {name: app or ""},
/// `hub.lang` {name: en | es-MX}, `hub.home` (back to the start screen: everything open is closed).
pub fn run(app: &mut UiApp, id: &str, params: &Params) -> Result<(), String> {
    match id {
        "hub.sample" => {
            let slug = params.name.clone().ok_or("hub.sample: name = an app")?;
            let cmd =
                sample_command(&slug).ok_or_else(|| format!("hub.sample: {} has no sample in this version yet", app_title_of(&slug)))?;
            app.run(cmd, &Params::default())
        }
        "hub.recent" => {
            let i = params.index.ok_or("hub.recent: index is required")?;
            let r = app.hub.recent.get(i).cloned().ok_or_else(|| format!("hub.recent: no recent file {i}"))?;
            let dir = r.dir.clone().ok_or_else(|| t(app.hub.loc(), "recent.noreopen"))?;
            let read = app.services.read_path.as_mut().ok_or_else(|| t("en", "recent.noreopen"))?;
            let path = std::path::Path::new(&dir).join(&r.name).display().to_string();
            match read(&path) {
                Ok(f) => {
                    app.open_file(&f);
                    Ok(())
                }
                Err(_) => {
                    let loc = app.hub.loc().to_string();
                    app.hub.recent.retain(|x| x != &r);
                    Err(t(&loc, "recent.gone"))
                }
            }
        }
        "hub.clear" => {
            app.hub.recent.clear();
            Ok(())
        }
        "hub.filter" => {
            app.hub.filter = params.name.clone().unwrap_or_default();
            Ok(())
        }
        "hub.lang" => {
            let l = params.name.clone().unwrap_or_else(|| "en".into());
            if l != "en" && l != "es-MX" {
                return Err(format!("hub.lang: {l} is not one of en, es-MX"));
            }
            app.set_locale(cc_lang::Locale::parse(&l).unwrap_or_default());
            Ok(())
        }
        "hub.home" => {
            app.doc = None;
            app.editor = None;
            app.source = None;
            app.pdf = None;
            app.mc = None;
            app.model3 = None;
            app.scene3 = None;
            app.ifc3 = None;
            app.ifc_groups.clear();
            app.civil = None;
            app.detail = None;
            app.part = None;
            app.error = None;
            app.views.clear();
            app.space = 0;
            app.message = String::new();
            Ok(())
        }
        other => Err(format!("unknown command {other}")),
    }
}

fn app_title_of(slug: &str) -> &'static str {
    APPS.iter().find(|a| a.0 == slug).map_or("This app", |a| a.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// host.js `whenText(now + d, now, 'en')` under TZ=Asia/Kolkata (Node 22).
    #[test]
    fn when_text_is_the_js_one() {
        let now = 1_791_810_123_000.0;
        let z = cc_clock::Zone::Fixed(330);
        for (d, want) in [
            (-10e3, "now"),
            (-44.4e3, "now"),
            (-45e3, "1 minute ago"),
            (-90e3, "1 minute ago"),
            (-150e3, "2 minutes ago"),
            (-3599e3, "60 minutes ago"),
            (-3600e3, "1 hour ago"),
            (-5400e3, "1 hour ago"),
            (-86399e3, "24 hours ago"),
            (-86400e3, "yesterday"),
            (-129600e3, "yesterday"),
            (-172800e3, "2 days ago"),
            (-596160e3, "7 days ago"),
            (-604800e3, "Oct 5, 2026"),
            (120e3, "in 2 minutes"),
            (86400e3, "tomorrow"),
            (-3456000e3, "Sep 2, 2026"),
        ] {
            assert_eq!(when_text(now + d, now, z), want, "{d}");
        }
        // 2026-10-01T20:00Z is already Oct 2 in Kolkata
        assert_eq!(when_text(1_790_884_800_000.0, now, z), "Oct 2, 2026");
        assert_eq!(when_text(1_790_884_800_000.0, now, cc_clock::Zone::Utc), "Oct 1, 2026");
    }

    #[test]
    fn hub_words_come_from_the_05_catalogs() {
        assert_eq!(t("en", "studio.name"), "CadCraft Studio");
        assert_ne!(t("es-MX", "recent.title"), t("en", "recent.title"));
        for (slug, ..) in APPS {
            assert!(!word("en", slug, "role").is_empty(), "{slug}");
        }
    }

    /// The 0.14.0 page: its words come from 0.5's file or 0.14.0's additions, the tiles fill a row as hub.css's grid
    /// does (`repeat(auto-fill, minmax(15.5rem, 1fr))` with a 1rem gap).
    #[test]
    fn the_start_screen_is_the_0140_page() {
        for k in ["studio.name", "tile.version", "tile.version.title", "tile.open", "apps.title", "recent.title", "drop.title", "drop.body"]
        {
            assert_ne!(t14("en", k), k, "{k}");
        }
        for k in ["news.title", "news.none", "updates.title", "updates.why.none", "help.title", "foot.line"] {
            assert_ne!(t14("en", k), k, "{k}");
        }
        assert_eq!(t14("en", "updates.why.none"), "This build has no updater.");
        assert_eq!(t14("en", "tile.version").replace("{v}", "0.14.0"), "Version 0.14.0");
        assert_eq!(t14("en", "no.such.key"), "no.such.key");
        for (w, n) in
            [(0.0, 1), (247.0, 1), (248.0, 1), (511.0, 1), (512.0, 2), (776.0, 3), (960.0, 3), (1040.0, 4), (1e9, 8), (f32::NAN, 1)]
        {
            assert_eq!(tiles_per_row(w), n, "{w}");
        }
    }

    #[test]
    fn recent_files_and_hub_commands() {
        let mut app = UiApp::default();
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/samples");
        let bytes = std::fs::read(format!("{dir}/kitchen-equipment.dwg")).unwrap();
        app.open_file(&crate::ImportedFile { name: "kitchen-equipment.dwg".into(), bytes, dir: Some(dir.into()) });
        assert_eq!(app.hub.recent.len(), 1);
        assert_eq!(app.hub.recent[0].app, "cadcraft");
        assert_eq!(app.active_app(), "cadcraft");
        app.run("hub.home", &Params::default()).unwrap();
        assert_eq!(app.active_app(), "studio");
        app.run("hub.sample", &Params { name: Some("civilcraft".into()), ..Default::default() }).unwrap();
        assert_eq!(app.active_app(), "civilcraft");
        assert!(app.run("hub.lang", &Params { name: Some("xx".into()), ..Default::default() }).is_err());
        assert!(app.run("hub.recent", &Params { index: Some(99), ..Default::default() }).is_err());
        for i in 0..40 {
            app.hub.note(&format!("f{i}.dwg"), None, "cadcraft", 0.0);
        }
        assert_eq!(app.hub.recent.len(), MAX_RECENT);
    }
}
