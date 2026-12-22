//! The best-route dialog (`civil.route`): the `eg-ui.js` route window (0.8 EG.71) over the `cc_civil::route` model —
//! the remembered `eg71` settings, the form fields with their JS validation, the search over the graded surface or the
//! existing ground, the status words, the summary rows, the profile chart, the point table, the alignment made from
//! the route (one undo step) and the point CSV through the save service. The Pick button turns on the `eg-route` tool
//! (the first and last clicked points become the ends, `eg-ui.js` `finish`).

use cc_civil::i18n::{F, t, t0};
use cc_civil::js::{arr, num_to_string};
use cc_civil::route;
use cc_civil::units::unit_of;
use serde_json::{Value, json};
use std::collections::HashMap;

use crate::civilview::CivilView;

/// The best-route dialog's kept state (`eg-ui.js` `routeState` + the `saved('eg71', ...)` object) and its last run.
#[derive(Clone, Debug)]
pub struct RouteDlg {
    pub open: bool,
    /// the remembered settings (`saved('eg71', ...)` overlay of the defaults)
    pub state: Value,
    /// the status paragraph (`status.textContent`; empty until a run)
    pub status: String,
    /// the status language key (`eg.rt.done`, `eg.rt.needpts`, `eg.rt.fail.<reason>`)
    pub status_key: String,
    /// the last `ui_run` result (empty before a run)
    pub result: Value,
    /// the form's input texts (the DOM's input values; an invalid entry stays visible as typed)
    texts: HashMap<String, String>,
    /// which fields are `aria-invalid`
    invalid: HashMap<String, bool>,
}

impl Default for RouteDlg {
    fn default() -> RouteDlg {
        RouteDlg {
            open: false,
            state: route::ui_state(None),
            status: String::new(),
            status_key: String::new(),
            result: Value::Null,
            texts: HashMap::new(),
            invalid: HashMap::new(),
        }
    }
}

impl RouteDlg {
    /// Forget the typed texts so the form shows the state's values again (a command changed the state).
    fn sync_texts(&mut self) {
        self.texts.clear();
        self.invalid.clear();
    }
}

/// A state value as the input's `value` (`obj[key] ?? ''`, a JS number as its string).
fn text_of(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.as_f64().map(num_to_string).unwrap_or_default(),
        Some(Value::Bool(b)) => if *b { "true" } else { "false" }.to_string(),
        _ => String::new(),
    }
}

/// `eg-ui.js` `field(ctx, label, S, key, {unit, min, max})` for a number field: a changed text is trimmed, its comma
/// read as a decimal point, and the number stored when finite and inside `min..max`; anything else marks the field
/// invalid and leaves the state alone. Returns true when the state changed.
fn field(
    ui: &mut egui::Ui,
    cv: &mut CivilView,
    key: &'static str,
    label: &str,
    unit: &str,
    min: f64,
    max: f64,
    tk: &crate::theme::Tokens,
) -> bool {
    let shown = format!("{label} ({unit})");
    let invalid = cv.route.invalid.get(key).copied().unwrap_or(false);
    ui.label(if invalid { egui::RichText::new(shown).color(tk.layers[0]) } else { egui::RichText::new(shown) });
    let mut txt = cv.route.texts.get(key).cloned().unwrap_or_else(|| text_of(cv.route.state.get(key)));
    let resp = ui.add(egui::TextEdit::singleline(&mut txt).desired_width(90.0).id_salt(format!("eg-rt-{key}")));
    if resp.changed() {
        cv.route.texts.insert(key.to_string(), txt.clone());
        let raw = txt.trim().replace(',', ".");
        let v = if raw.is_empty() {
            None
        } else {
            cc_civil::units::is_num_str(&raw).then(|| cc_civil::js::str_to_number(&raw)).filter(|x| x.is_finite() && *x >= min && *x <= max)
        };
        match v {
            Some(x) => {
                cv.route.invalid.insert(key.to_string(), false);
                if let Some(m) = cv.route.state.as_object_mut() {
                    m.insert(key.into(), json!(x));
                }
                ui.end_row();
                return true;
            }
            None => {
                cv.route.invalid.insert(key.to_string(), true);
            }
        }
    }
    ui.end_row();
    false
}

/// The search over the dialog's remembered state: the graded surface, else the existing ground (`ctx.graded().surface
/// || ctx.ground()`), with the unit's volume factor. The status, key and result land on the dialog; the state is saved
/// as `go()` does (`save('eg71', S)`).
pub fn route_run(cv: &mut CivilView) {
    let state = route::ui_state(Some(&cv.route.state));
    let units = cv.project.units().to_string();
    let g = cv.project.graded();
    let eg = cv.project.eg();
    let surface = g.surface.as_deref().or(eg.surface.as_ref());
    let ground = |x: f64, y: f64| surface.and_then(|s| s.z_at(x, y));
    let r = route::ui_run(&ground, &state, &units);
    cv.route.status = r.get("status").and_then(Value::as_str).unwrap_or("").to_string();
    cv.route.status_key = r.get("statusKey").and_then(Value::as_str).unwrap_or("").to_string();
    cv.route.result = r;
    cv.route.state = state;
    cv.prefs_dirty = true;
}

/// The radius of the dialog's state as `makeAlignment` reads `R = S.radius` (`Number`).
fn state_number(state: &Value, key: &str) -> f64 {
    match state.get(key) {
        Some(Value::Number(n)) => n.as_f64().filter(|x| x.is_finite()).unwrap_or(0.0),
        Some(Value::String(s)) => {
            let t = cc_civil::js::trim(s);
            if t.is_empty() {
                0.0
            } else {
                cc_civil::units::is_num_str(t).then(|| cc_civil::js::str_to_number(t)).filter(|x| x.is_finite()).unwrap_or(f64::NAN)
            }
        }
        Some(Value::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(Value::Null) => 0.0,
        _ => f64::NAN,
    }
}

/// `eg-ui.js` `makeAlignment(r)`: an alignment from the last route's path — every point a PI, its radius clamped at an
/// interior bend when `radius > 0` (`ui_alignment_pis`), the next `a` id from `nextId`, the name `eg.rt.name` with the
/// alignment count + 1, one undo step with the label `eg.rt.undo`; says `eg.rt.made`.
pub fn route_make_alignment(cv: &mut CivilView) -> Result<(), String> {
    let path = route::read_path(cv.route.result.get("result").and_then(|r| r.get("path")));
    if path.len() < 2 {
        return Err("civil.route: run the route first".into());
    }
    let state = route::ui_state(Some(&cv.route.state));
    let radius = state_number(&state, "radius");
    let pis = route::ui_alignment_pis(&path, if radius.is_finite() { radius } else { 0.0 });
    let id = cv.project.next_id("a");
    let n = arr(cv.project.state.get("alignments")).len() + 1;
    let name = t("eg.rt.name", &[("n", F::N(n as f64))]);
    let al = json!({ "id": id, "name": name, "start": 0.0, "pis": pis, "pvis": [] });
    cv.project.change(&t0("eg.rt.undo"), &mut |s: &mut Value| {
        if let Some(l) = s.get_mut("alignments").and_then(Value::as_array_mut) {
            l.push(al.clone());
        }
    });
    cv.message = t0("eg.rt.made");
    Ok(())
}

/// The point CSV of the last route for `civil.route.csv` (`dl(stem('route') + '.csv', ...)`): (file name, bytes, the
/// status line after saving).
pub fn route_csv(cv: &CivilView) -> Option<(String, Vec<u8>, String)> {
    let csv = cv.route.result.get("csv").and_then(Value::as_str)?;
    Some(("route.csv".to_string(), csv.as_bytes().to_vec(), "route: route.csv saved".to_string()))
}

/// `civil.route` (also the `route_window` buttons): JSON `{ui:{...}}` sets remembered settings, `{run:true}` searches
/// over the project's ground, `{make:true}` makes an alignment from the last route, `{finish:[[x,y],...]}` is the
/// `eg-route` tool's finish (the first and last points become the ends, rounded to 3 decimals, then the run), `{pick:true}`
/// closes the dialog and turns on the `eg-route` tool; `"off"` closes, `{}` opens.
pub fn route_command(cv: &mut CivilView, name: &str) -> Result<(), String> {
    let n = name.trim();
    if n == "off" {
        cv.route.open = false;
        return Ok(());
    }
    if n.is_empty() {
        cv.route.open = true;
        return Ok(());
    }
    let v: Value = serde_json::from_str(n).map_err(|e| format!("civil.route: {e}"))?;
    if let Some(ui) = v.get("ui") {
        let cur = route::ui_state(Some(&cv.route.state));
        let Some(mut m) = cur.as_object().cloned() else { return Ok(()) };
        if let Some(o) = ui.as_object() {
            for (k, x) in o {
                if m.contains_key(k) {
                    // a JS number is a double: `10` is stored as 10.0, as the saved state and the prefs round trip have it
                    let x = match x {
                        Value::Number(n) => n.as_f64().map_or_else(|| x.clone(), |f| json!(f)),
                        _ => x.clone(),
                    };
                    m.insert(k.clone(), x);
                }
            }
        }
        cv.route.state = Value::Object(m);
        cv.route.sync_texts();
        cv.prefs_dirty = true;
        return Ok(());
    }
    if v.get("run").and_then(Value::as_bool) == Some(true) {
        route_run(cv);
        return Ok(());
    }
    if v.get("make").and_then(Value::as_bool) == Some(true) {
        return route_make_alignment(cv);
    }
    if v.get("pick").and_then(Value::as_bool) == Some(true) {
        cv.route.open = false;
        cv.show3d = false;
        cv.set_tool(crate::civiltools::Tool::Route);
        return Ok(());
    }
    if let Some(pts) = v.get("finish") {
        let pts: Vec<(f64, f64)> = arr(Some(pts))
            .iter()
            .filter_map(|p| {
                if let Some(a) = p.as_array() {
                    Some((a.first()?.as_f64()?, a.get(1)?.as_f64()?))
                } else {
                    Some((p.get("x")?.as_f64()?, p.get("y")?.as_f64()?))
                }
            })
            .collect();
        if !tool_finish(cv, &pts) {
            return Err(cv.message.clone());
        }
        return Ok(());
    }
    Err("civil.route: {} | off | JSON {ui, run, make, finish, pick}".into())
}

/// `eg-ui.js` `finish` on `eg-route`: fewer than two points refuses and says `eg.rt.need2`; else the first and last
/// points become the dialog's start / end (rounded to 3 decimals via `ui_ends_from_tool`), the dialog opens and runs.
pub fn tool_finish(cv: &mut CivilView, pts: &[(f64, f64)]) -> bool {
    let Some(e) = route::ui_ends_from_tool(pts) else {
        cv.message = t0("eg.rt.need2");
        return false;
    };
    let cur = route::ui_state(Some(&cv.route.state));
    if let Some(m) = cur.as_object().cloned() {
        let mut m = m;
        m.insert("fx".into(), json!(e[0]));
        m.insert("fy".into(), json!(e[1]));
        m.insert("tx".into(), json!(e[2]));
        m.insert("ty".into(), json!(e[3]));
        cv.route.state = Value::Object(m);
    }
    cv.route.sync_texts();
    cv.route.open = true;
    cv.route.result = Value::Null;
    route_run(cv);
    true
}

/// The form's field descriptors: (key, label key, unit, min, max). The unit of the unit-bearing fields is the
/// project's short length unit; `earth` is `eg.rt.earth.u` with the volume unit.
fn descriptors(units: &str) -> Vec<(&'static str, &'static str, String, f64, f64)> {
    let u = unit_of(units);
    let earth_unit = t("eg.rt.earth.u", &[("u", F::from(u.vol))]);
    vec![
        ("fx", "eg.rt.fx", u.short.to_string(), f64::NEG_INFINITY, f64::INFINITY),
        ("fy", "eg.rt.fy", u.short.to_string(), f64::NEG_INFINITY, f64::INFINITY),
        ("tx", "eg.rt.tx", u.short.to_string(), f64::NEG_INFINITY, f64::INFINITY),
        ("ty", "eg.rt.ty", u.short.to_string(), f64::NEG_INFINITY, f64::INFINITY),
        ("grade", "eg.rt.grade", "%".to_string(), 0.1, 100.0),
        ("radius", "eg.rt.radius", u.short.to_string(), 0.0, 1e5),
        ("width", "eg.rt.width", u.short.to_string(), 0.0, 1000.0),
        ("side", "eg.rt.side", "H:1V".to_string(), 0.0, 20.0),
        ("earth", "eg.rt.earth", earth_unit, 0.0, 1e6),
        ("cell", "eg.rt.cell", u.short.to_string(), 0.0, 1e5),
    ]
}

/// The best-route window (`eg-ui.js` `route()`): the lead note (or `eg.rt.noground`), the labelled form, Pick and Run,
/// the status paragraph, the summary rows, the profile chart, the point table and the Make an alignment / CSV buttons.
pub fn route_window(cv: &mut CivilView, ctx: &egui::Context, tk: &crate::theme::Tokens, acts: &mut Vec<(&'static str, String)>) {
    if !cv.route.open {
        return;
    }
    let units = cv.project.units().to_string();
    let u = unit_of(&units);
    let has_ground = {
        let g = cv.project.graded();
        let eg = cv.project.eg();
        g.surface.is_some() || eg.surface.is_some()
    };
    let has_result = cv.route.result.get("ok") == Some(&Value::Bool(true));
    let result = cv.route.result.clone();
    let status = cv.route.status.clone();
    let mut open = true;
    let mut changed = false;
    let mut want: Option<(&'static str, String)> = None;
    egui::Window::new(t0("eg.rt.title")).open(&mut open).default_width(560.0).show(ctx, |ui| {
        ui.label(egui::RichText::new(t0("eg.rt.lead")).small().color(tk.text_dim));
        if !has_ground {
            ui.label(egui::RichText::new(t0("eg.rt.noground")).small().color(tk.text_dim));
            return;
        }
        let desc = descriptors(&units);
        egui::Grid::new("eg-rt-form").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            for (key, label, unit, min, max) in desc {
                changed |= field(ui, cv, key, &t0(label), &unit, min, max, tk);
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button(t0("eg.rt.pick")).clicked() {
                want = Some(("civil.route", r#"{"pick":true}"#.to_string()));
            }
            if ui.button(t0("eg.rt.run")).clicked() {
                want = Some(("civil.route", r#"{"run":true}"#.to_string()));
            }
        });
        if !status.is_empty() {
            ui.label(egui::RichText::new(&status).small().color(tk.text_dim));
        }
        if has_result {
            if let Some(summary) = result.get("summary").and_then(Value::as_array) {
                egui::Grid::new("eg-rt-summary").num_columns(2).spacing([12.0, 2.0]).show(ui, |ui| {
                    for row in summary {
                        ui.label(row.get("label").and_then(Value::as_str).unwrap_or(""));
                        ui.label(egui::RichText::new(row.get("value").and_then(Value::as_str).unwrap_or("")).strong());
                        ui.end_row();
                    }
                });
            }
            // the profile chart (drawProfile(cv, prof)): distance along the route against ground z
            let prof: Vec<(f64, f64)> = arr(result.get("profile"))
                .iter()
                .filter_map(|q| Some((q.as_array()?.first()?.as_f64()?, q.as_array()?.get(1)?.as_f64()?)))
                .collect();
            if prof.len() >= 2 {
                ui.label(egui::RichText::new(t0("eg.rt.profile")).small().color(tk.text_dim));
                let (resp, painter) = ui.allocate_painter(egui::vec2(520.0, 140.0), egui::Sense::hover());
                let r = resp.rect;
                painter.rect_stroke(r, 2.0, egui::Stroke::new(1.0, tk.line), egui::StrokeKind::Middle);
                let dmax = prof.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
                let (mut zmin, mut zmax) = (f64::INFINITY, f64::NEG_INFINITY);
                for p in &prof {
                    zmin = zmin.min(p.1);
                    zmax = zmax.max(p.1);
                }
                if dmax.is_finite() && zmin.is_finite() && zmax.is_finite() && dmax > 0.0 {
                    let span = if (zmax - zmin).abs() < 1e-9 { 1.0 } else { zmax - zmin };
                    let at = |p: &(f64, f64)| {
                        egui::pos2(
                            r.min.x + 8.0 + (r.width() - 16.0) * (p.0 / dmax) as f32,
                            r.max.y - 8.0 - (r.height() - 16.0) * ((p.1 - zmin) / span) as f32,
                        )
                    };
                    let pts: Vec<egui::Pos2> = prof.iter().map(&at).collect();
                    painter.add(egui::Shape::line(pts, egui::Stroke::new(1.5, tk.accent)));
                }
            }
            // the point table (table(ctx, [pt, x, y, z, sta], rows))
            let pts = result.get("points").and_then(Value::as_array).cloned().unwrap_or_default();
            egui::ScrollArea::vertical().max_height(220.0).id_salt("eg-rt-points").show(ui, |ui| {
                egui::Grid::new("eg-rt-points-grid").num_columns(5).striped(true).show(ui, |ui| {
                    for h in [
                        t0("eg.rt.c.pt"),
                        "x".to_string(),
                        "y".to_string(),
                        t("eg.rt.c.z", &[("u", F::from(u.short))]),
                        t("eg.rt.c.sta", &[("u", F::from(u.short))]),
                    ] {
                        ui.label(egui::RichText::new(h).strong());
                    }
                    ui.end_row();
                    for row in &pts {
                        for c in arr(Some(row)) {
                            ui.label(c.as_str().map(str::to_string).unwrap_or_else(|| text_of(Some(c))));
                        }
                        ui.end_row();
                    }
                });
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button(t0("eg.rt.make")).clicked() {
                    want = Some(("civil.route", r#"{"make":true}"#.to_string()));
                }
                if ui.button("CSV").clicked() {
                    want = Some(("civil.route.csv", String::new()));
                }
            });
        }
    });
    if changed {
        cv.prefs_dirty = true;
    }
    if !open {
        cv.route.open = false;
    }
    if let Some(a) = want {
        acts.push(a);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::civiltools::Tool;
    use cc_civil::project::Project;
    use serde_json::json;

    fn flat() -> CivilView {
        // a flat 300 × 300 ground at z = 10
        CivilView::import_points("1,0,0,10\n2,300,0,10\n3,300,300,10\n4,0,300,10\n", "flat.csv")
    }

    #[test]
    fn the_route_command_opens_sets_runs_and_makes_an_alignment() {
        let mut cv = flat();
        route_command(&mut cv, "").expect("open");
        assert!(cv.route.open);
        assert_eq!(cv.route.state["grade"], json!(8.0), "the saved defaults");
        route_command(&mut cv, r#"{"ui":{"fx":10,"fy":10,"tx":290,"ty":290,"cell":20,"grade":8,"radius":9}}"#).expect("ui");
        assert_eq!(cv.route.state["fx"], json!(10.0));
        assert_eq!(cv.route.state["cell"], json!(20.0));
        assert!(cv.prefs_dirty, "the settings change marks the prefs dirty");
        route_command(&mut cv, r#"{"run":true}"#).expect("run");
        assert_eq!(cv.route.status_key, "eg.rt.done");
        assert!(cv.route.status.starts_with("Searched "), "{}", cv.route.status);
        let r = &cv.route.result;
        assert_eq!(r["ok"], json!(true));
        assert_eq!(r["result"]["found"], json!(true));
        assert!(r["result"]["path"].as_array().is_some_and(|p| p.len() >= 2));
        assert!(r["summary"].as_array().is_some_and(|s| s.len() == 3), "width 0: no cut / fill rows");
        assert_eq!(r["points"][0].as_array().map(Vec::len), Some(5));
        assert_eq!(r["profile"][0].as_array().map(Vec::len), Some(2));
        assert!(r["csv"].as_str().unwrap_or("").starts_with("point,x,y,z,station\r\n"));
        // make an alignment: one undo step, the PIs from the path, seq moved
        let npath = route::read_path(cv.route.result["result"].get("path")).len();
        route_command(&mut cv, r#"{"make":true}"#).expect("make");
        let als = arr(cv.project.state.get("alignments"));
        assert_eq!(als.len(), 1);
        assert_eq!(als[0]["name"], json!("Best route 1"));
        assert_eq!(als[0]["pis"].as_array().map(Vec::len), Some(npath));
        assert_eq!(cv.message, "Alignment made from the route.");
        assert_eq!(cv.project.undo_stack.len(), 1, "one undo step");
        cv.project.undo();
        assert!(arr(cv.project.state.get("alignments")).is_empty());
        // a window with no route run, so no path to make: an error
        let mut none = flat();
        assert!(route_command(&mut none, r#"{"make":true}"#).is_err());
    }

    #[test]
    fn the_route_commands_failures_and_csv() {
        let mut cv = flat();
        // no ends: eg.rt.needpts
        route_command(&mut cv, r#"{"run":true}"#).expect("run");
        assert_eq!(cv.route.status_key, "eg.rt.needpts");
        assert_eq!(cv.route.status, "Give a start and an end point first.");
        // same point: eg.rt.fail.same
        route_command(&mut cv, r#"{"ui":{"fx":5,"fy":5,"tx":5,"ty":5}}"#).expect("ui");
        route_command(&mut cv, r#"{"run":true}"#).expect("run");
        assert_eq!(cv.route.status_key, "eg.rt.fail.same");
        assert_eq!(cv.route.result["ok"], json!(false));
        assert!(cv.route.result.get("csv").is_none(), "a failed route has no output");
        // bad JSON and an unknown action are errors
        assert!(route_command(&mut cv, "not json").is_err());
        assert!(route_command(&mut cv, r#"{"nope":1}"#).is_err());
        // a good route then the CSV: route.csv with the point rows
        route_command(&mut cv, r#"{"ui":{"fx":10,"fy":10,"tx":290,"ty":290,"cell":20}}"#).expect("ui");
        route_command(&mut cv, r#"{"run":true}"#).expect("run");
        let (fname, bytes, said) = route_csv(&cv).expect("csv");
        assert_eq!(fname, "route.csv");
        let text = String::from_utf8(bytes).expect("utf8");
        assert!(text.starts_with("point,x,y,z,station\r\n"));
        assert!(text.lines().count() >= 3);
        assert!(said.contains("route.csv"));
        route_command(&mut cv, "off").expect("off");
        assert!(!cv.route.open);
    }

    #[test]
    fn the_route_tool_finish_sets_the_ends_and_runs() {
        let mut cv = flat();
        // Pick: the dialog closes, the route tool is on
        route_command(&mut cv, r#"{"pick":true}"#).expect("pick");
        assert!(!cv.route.open);
        assert_eq!(cv.tools.tool, Tool::Route);
        cv.click(10.0, 10.0);
        cv.click(290.0, 290.0);
        assert_eq!(cv.tools.draft.len(), 2);
        cv.finish();
        assert_eq!(cv.tools.tool, Tool::Select, "the tool goes back to Select");
        assert!(cv.route.open, "the dialog opens again");
        assert_eq!(cv.route.status_key, "eg.rt.done");
        assert_eq!(cv.route.state["fx"], json!(10.0));
        assert_eq!(cv.route.state["tx"], json!(290.0));
        assert_eq!(cv.route.state["ty"], json!(290.0));
        // one point is refused: says eg.rt.need2 and keeps the draft
        route_command(&mut cv, r#"{"pick":true}"#).expect("pick");
        cv.click(10.0, 10.0);
        cv.finish();
        assert_eq!(cv.message, "Click the start, then the end, then press Enter.");
        assert_eq!(cv.tools.draft.len(), 1, "the draft is left for the next click");
        // an end rounded to 3 decimals, through the command
        route_command(&mut cv, r#"{"finish":[[1.23456,2.00004],[50.0,60.0],[99.9996,-0.0004]]}"#).expect("finish");
        assert_eq!(cv.route.state["fx"], json!(1.235));
        assert_eq!(cv.route.state["tx"], json!(100.0));
    }

    #[test]
    fn the_route_dialog_round_trips_through_the_prefs() {
        let mut cv = flat();
        route_command(&mut cv, r#"{"ui":{"fx":10,"fy":10,"tx":290,"ty":290,"cell":20}}"#).expect("ui");
        route_command(&mut cv, r#"{"run":true}"#).expect("run");
        let p = cv.prefs_json();
        let mut b = CivilView::new(Project::new(), "");
        b.load_prefs(&p);
        assert_eq!(b.route.state["fx"], json!(10.0));
        assert_eq!(b.route.state["cell"], json!(20.0));
        assert_eq!(b.route.state["grade"], json!(8.0));
        // the command's ui object overrides only known settings
        route_command(&mut cv, r#"{"ui":{"unknown":1,"grade":12}}"#).expect("ui");
        assert!(cv.route.state.get("unknown").is_none());
        assert_eq!(cv.route.state["grade"], json!(12.0));
        assert_eq!(cv.route.state["cell"], json!(20.0), "the other settings stay");
    }
}
